use std::{
    any::Any,
    ffi::c_char,
    mem::{MaybeUninit, size_of},
    panic::{AssertUnwindSafe, catch_unwind},
};

pub const KIND_WORKFLOW_ACTIVATION: i32 = 1;
pub const KIND_ACTIVITY_TASK: i32 = 2;
pub const KIND_WORKFLOW_COMPLETED: i32 = 3;
pub const KIND_ACTIVITY_COMPLETED: i32 = 4;
pub const KIND_SHUTDOWN_FINALIZED: i32 = 5;
pub const KIND_RPC_RESULT: i32 = 6;
pub const KIND_LOG: i32 = 7;

pub const STATUS_OK: i32 = 0;
pub const STATUS_ERROR: i32 = 1;
pub const STATUS_SHUTDOWN: i32 = 2;

pub const CALL_OK: i32 = 0;
pub const CALL_FAILED: i32 = 1;

pub(crate) const NEXT_EVENTS_FAILED: usize = usize::MAX;

const INVALID_BUFFER: &str = "Invalid input buffer";

#[repr(C)]
pub struct TpbEvent {
    pub tag: u64,
    pub kind: i32,
    pub status: i32,
    pub data: *mut u8,
    pub len: usize,
}

pub fn into_raw_bytes(bytes: Box<[u8]>) -> (*mut u8, usize) {
    if bytes.is_empty() {
        return (std::ptr::null_mut(), 0);
    }
    let len = bytes.len();
    (Box::into_raw(bytes).cast(), len)
}

pub unsafe fn object<'a, T>(ptr: *mut T) -> Option<&'a T> {
    unsafe { ptr.as_ref() }
}

pub unsafe fn required<'a, T>(ptr: *mut T, name: &str) -> Result<&'a T, String> {
    unsafe { object(ptr) }.ok_or_else(|| format!("The {name} pointer is null"))
}

pub unsafe fn bytes<'a>(data: *const c_char, len: usize) -> Result<&'a [u8], String> {
    if len == 0 {
        return Ok(&[]);
    }
    if data.is_null() || len > isize::MAX as usize {
        return Err(INVALID_BUFFER.into());
    }
    Ok(unsafe { std::slice::from_raw_parts(data.cast(), len) })
}

pub unsafe fn events_out<'a>(out: *mut TpbEvent, max: usize) -> &'a mut [MaybeUninit<TpbEvent>] {
    if out.is_null()
        || !out.is_aligned()
        || max == 0
        || max > isize::MAX as usize / size_of::<TpbEvent>()
    {
        return &mut [];
    }
    unsafe { std::slice::from_raw_parts_mut(out.cast(), max) }
}

fn drop_contained(value: Box<dyn Any + Send>) {
    if let Err(panic) = catch_unwind(AssertUnwindSafe(|| drop(value))) {
        std::mem::forget(panic);
    }
}

pub fn panic_message(panic: Box<dyn Any + Send>) -> String {
    let message = panic
        .downcast_ref::<&str>()
        .map(|message| (*message).to_owned())
        .or_else(|| panic.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "unknown panic".to_owned());
    drop_contained(panic);
    format!("Panic in temporal-php-bridge: {message}")
}

pub fn guard<T>(fallback: impl FnOnce(String) -> T, body: impl FnOnce() -> T) -> T {
    catch_unwind(AssertUnwindSafe(body)).unwrap_or_else(|panic| fallback(panic_message(panic)))
}

pub unsafe fn call<T, R: Copy>(ptr: *mut T, failed: R, body: impl FnOnce(&T) -> R) -> R {
    guard(|_| failed, || unsafe { object(ptr) }.map_or(failed, body))
}

pub unsafe fn construct<T>(
    err: *mut *mut u8,
    err_len: *mut usize,
    body: impl FnOnce() -> Result<T, String>,
) -> *mut T {
    let reported = !err.is_null() && !err_len.is_null();
    if reported {
        unsafe {
            err.write(std::ptr::null_mut());
            err_len.write(0);
        }
    }
    let message = match catch_unwind(AssertUnwindSafe(body)) {
        Ok(Ok(value)) => return Box::into_raw(Box::new(value)),
        Ok(Err(message)) => message,
        Err(panic) => panic_message(panic),
    };
    if reported {
        let (data, len) = into_raw_bytes(message.into_bytes().into_boxed_slice());
        unsafe {
            err.write(data);
            err_len.write(len);
        }
    }
    std::ptr::null_mut()
}

pub unsafe fn release<T>(value: *mut T) {
    guard(
        |_| (),
        || {
            if !value.is_null() {
                drop(unsafe { Box::from_raw(value) });
            }
        },
    )
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn tpb_bytes_free(data: *mut u8, len: usize) {
    guard(
        |_| (),
        || {
            if !data.is_null() && len > 0 {
                drop(unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(data, len)) });
            }
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::view;

    #[test]
    fn construct_returns_errors_and_panics_through_the_error_pointers() {
        let (mut err, mut err_len) = (std::ptr::null_mut(), 0);
        let failed: Result<u8, String> = Err("no worker".into());
        assert!(unsafe { construct(&mut err, &mut err_len, || failed) }.is_null());
        assert_eq!(view(err, err_len), b"no worker");
        unsafe { tpb_bytes_free(err, err_len) };

        let panicked = unsafe {
            construct(&mut err, &mut err_len, || -> Result<u8, String> {
                panic!("boom")
            })
        };
        assert!(panicked.is_null());
        assert_eq!(view(err, err_len), b"Panic in temporal-php-bridge: boom");
        unsafe { tpb_bytes_free(err, err_len) };

        let unreported: Result<u8, String> = Err("lost".into());
        let null = std::ptr::null_mut();
        assert!(unsafe { construct(null, std::ptr::null_mut(), || unreported) }.is_null());
    }

    #[test]
    fn construct_clears_the_error_pointers_on_success() {
        let (mut err, mut err_len) = (std::ptr::dangling_mut::<u8>(), 7);
        let built = unsafe { construct(&mut err, &mut err_len, || Ok::<u8, String>(1)) };
        assert!(!built.is_null());
        assert_eq!((err, err_len), (std::ptr::null_mut(), 0));
        unsafe { release(built) };
    }

    #[test]
    fn panic_message_reads_str_and_string_payloads() {
        let message = |payload: Box<dyn Any + Send>| panic_message(payload);
        assert_eq!(message(Box::new("a")), "Panic in temporal-php-bridge: a");
        assert_eq!(
            message(Box::new(String::from("b"))),
            "Panic in temporal-php-bridge: b"
        );
        assert_eq!(
            message(Box::new(42)),
            "Panic in temporal-php-bridge: unknown panic"
        );
    }

    #[test]
    fn panic_payload_that_panics_on_drop_is_contained() {
        struct PanicsOnDrop;
        impl Drop for PanicsOnDrop {
            fn drop(&mut self) {
                panic!("drop")
            }
        }
        let reported = guard(|message| message, || std::panic::panic_any(PanicsOnDrop));
        assert_eq!(reported, "Panic in temporal-php-bridge: unknown panic");
    }

    #[test]
    fn input_buffers_reject_null_with_a_length() {
        assert_eq!(unsafe { bytes(std::ptr::null(), 0) }, Ok(&[][..]));
        assert_eq!(
            unsafe { bytes(std::ptr::null(), 3) },
            Err(INVALID_BUFFER.to_owned())
        );
        let data = b"abc";
        assert_eq!(
            unsafe { bytes(data.as_ptr().cast(), usize::MAX) },
            Err(INVALID_BUFFER.to_owned())
        );
        assert_eq!(unsafe { bytes(data.as_ptr().cast(), 3) }, Ok(&data[..]));
    }

    #[test]
    fn oversized_event_buffers_take_nothing() {
        let mut event = MaybeUninit::<TpbEvent>::uninit();
        assert!(unsafe { events_out(event.as_mut_ptr(), usize::MAX) }.is_empty());
        assert_eq!(unsafe { events_out(event.as_mut_ptr(), 1) }.len(), 1);
    }

    #[test]
    fn misaligned_event_buffers_take_nothing() {
        let mut storage = [const { MaybeUninit::<TpbEvent>::uninit() }; 2];
        let misaligned = storage
            .as_mut_ptr()
            .cast::<u8>()
            .wrapping_add(1)
            .cast::<TpbEvent>();
        assert!(unsafe { events_out(misaligned, 1) }.is_empty());
    }

    #[test]
    fn freeing_null_does_nothing() {
        unsafe {
            tpb_bytes_free(std::ptr::null_mut(), 0);
            release(std::ptr::null_mut::<u8>());
        }
    }
}
