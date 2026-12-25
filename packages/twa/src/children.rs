use crate::error::catches;
use std::cell::Cell;
use std::fs::DirBuilder;
use std::io::{self, Read};
use std::os::fd::IntoRawFd;
use std::os::unix::fs::{DirBuilderExt, MetadataExt};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf, absolute};
use std::process::{Child, Command, ExitStatus, Output, Stdio};
use std::sync::atomic::{AtomicI32, AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

const STOP_TIME: Duration = Duration::from_secs(2);
pub(crate) const START_TIME: Duration = Duration::from_secs(if cfg!(test) { 3 } else { 30 });
const WALL_TIME_OF_CPU_TIME: u32 = 200;
const POLL: Duration = Duration::from_millis(5);
const STOP_SIGNALS: [i32; 3] = [libc::SIGINT, libc::SIGTERM, libc::SIGHUP];
const SIGNAL_EXIT_BASE: i32 = 128;
const PANIC_EXIT: i32 = 101;
const PARENT: &str = "twa-children";

struct Owned {
    groups: Vec<u32>,
    directories: Vec<PathBuf>,
}

static OWNED: Mutex<Owned> = Mutex::new(Owned { groups: Vec::new(), directories: Vec::new() });
static SIGNAL_PIPE: AtomicI32 = AtomicI32::new(-1);
static NEXT: AtomicU32 = AtomicU32::new(0);

thread_local! {
    static CHARGED: Cell<Duration> = const { Cell::new(Duration::ZERO) };
}

fn owned() -> MutexGuard<'static, Owned> {
    OWNED.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(crate) fn spawn(command: &mut Command) -> io::Result<Child> {
    let mut owned = owned();
    owned.groups.retain(|pid| unreaped(*pid));
    let child = command.process_group(0).spawn()?;
    owned.groups.push(child.id());
    Ok(child)
}

pub(crate) fn output(command: &mut Command) -> io::Result<Output> {
    spawn(command.stdout(Stdio::piped()).stderr(Stdio::piped()))?.wait_with_output()
}

pub(crate) fn spent() -> Duration {
    let mut time: libc::timespec = unsafe { std::mem::zeroed() };
    unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &raw mut time) };

    CHARGED.get() + Duration::new(u64::try_from(time.tv_sec).unwrap_or_default(), u32::try_from(time.tv_nsec).unwrap_or_default())
}

pub(crate) fn charge(time: Duration) {
    CHARGED.set(CHARGED.get() + time);
}

pub(crate) fn reap(child: &Child) -> io::Result<Option<(ExitStatus, Duration)>> {
    let pid = i32::try_from(child.id()).map_err(io::Error::other)?;
    let mut status = 0;
    let mut usage: libc::rusage = unsafe { std::mem::zeroed() };
    match unsafe { libc::wait4(pid, &raw mut status, libc::WNOHANG, &raw mut usage) } {
        0 => Ok(None),
        -1 => Err(io::Error::last_os_error()),
        _ => Ok(Some((ExitStatus::from_raw(status), duration(usage.ru_utime) + duration(usage.ru_stime)))),
    }
}

fn duration(time: libc::timeval) -> Duration {
    Duration::from_secs(u64::try_from(time.tv_sec).unwrap_or_default()) + Duration::from_micros(u64::try_from(time.tv_usec).unwrap_or_default())
}

pub(crate) fn makes_no_progress(started: Instant, used: Duration) -> bool {
    started.elapsed() >= START_TIME + used * WALL_TIME_OF_CPU_TIME
}

pub(crate) fn kill(child: &mut Child) {
    signal_group(child.id(), libc::SIGKILL);
    let _ = child.wait();
}

#[cfg(target_os = "macos")]
pub(crate) fn memory(pid: u32) -> u64 {
    let mut usage: libc::rusage_info_v2 = unsafe { std::mem::zeroed() };
    let read = i32::try_from(pid).is_ok_and(|pid| unsafe { libc::proc_pid_rusage(pid, libc::RUSAGE_INFO_V2, (&raw mut usage).cast()) } == 0);
    if read { usage.ri_phys_footprint } else { 0 }
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn memory(pid: u32) -> u64 {
    let pages = std::fs::read_to_string(format!("/proc/{pid}/statm")).ok().and_then(|text| text.split_whitespace().nth(1)?.parse::<u64>().ok());
    pages.unwrap_or_default() * u64::try_from(unsafe { libc::sysconf(libc::_SC_PAGESIZE) }).unwrap_or_default()
}

#[cfg(target_os = "macos")]
pub(crate) fn cpu_time(pid: u32) -> Option<Duration> {
    #[repr(C)]
    struct Timebase {
        numer: u32,
        denom: u32,
    }
    unsafe extern "C" {
        fn mach_timebase_info(info: *mut Timebase) -> i32;
    }
    let mut usage: libc::rusage_info_v0 = unsafe { std::mem::zeroed() };
    let mut timebase = Timebase { numer: 0, denom: 0 };
    let read = unsafe {
        libc::proc_pid_rusage(i32::try_from(pid).ok()?, libc::RUSAGE_INFO_V0, (&raw mut usage).cast()) == 0 && mach_timebase_info(&raw mut timebase) == 0
    };
    let ticks = u128::from(usage.ri_user_time + usage.ri_system_time) * u128::from(timebase.numer) / u128::from(timebase.denom.max(1));
    read.then(|| Duration::from_nanos(u64::try_from(ticks).unwrap_or(u64::MAX)))
}

#[cfg(target_os = "linux")]
pub(crate) fn cpu_time(pid: u32) -> Option<Duration> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let fields: Vec<&str> = stat.rsplit_once(')')?.1.split_whitespace().collect();
    let ticks = fields.get(11)?.parse::<u64>().ok()? + fields.get(12)?.parse::<u64>().ok()?;
    let rate = u64::try_from(unsafe { libc::sysconf(libc::_SC_CLK_TCK) }).ok().filter(|rate| *rate > 0)?;
    Some(Duration::from_nanos(ticks.saturating_mul(1_000_000_000) / rate))
}

fn parent() -> io::Result<PathBuf> {
    Ok(absolute(std::env::temp_dir())?.join(PARENT))
}

pub fn directory(kind: &str) -> io::Result<PathBuf> {
    let mut owned = owned();
    let parent = parent()?;
    DirBuilder::new().recursive(true).mode(0o700).create(&parent)?;
    let path = parent.join(format!("{kind}-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    DirBuilder::new().mode(0o700).create(&path)?;
    owned.directories.push(path.clone());
    Ok(path)
}

pub(crate) fn remove(path: &Path) {
    let mut owned = owned();
    remove_owned(path);
    owned.directories.retain(|directory| directory != path);
}

fn remove_owned(path: &Path) {
    if let Ok(parent) = parent()
        && path.parent() == Some(parent.as_path())
        && path.file_name().is_some()
    {
        let _ = std::fs::remove_dir_all(path);
    }
}

pub fn guard() {
    remove_abandoned();
    if let Ok((mut reader, writer)) = io::pipe() {
        SIGNAL_PIPE.store(writer.into_raw_fd(), Ordering::Relaxed);
        for signal in STOP_SIGNALS {
            unsafe { libc::signal(signal, received as *const () as libc::sighandler_t) };
        }
        thread::spawn(move || {
            let mut signal = [0];
            if reader.read_exact(&mut signal).is_ok() {
                let _owned = stop_all();
                std::process::exit(SIGNAL_EXIT_BASE + i32::from(signal[0]));
            }
        });
    }
    let report = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        report(panic);
        if catches() {
            return;
        }
        let _owned = stop_all();
        std::process::exit(PANIC_EXIT);
    }));
}

fn remove_abandoned() {
    let Ok(entries) = parent().and_then(std::fs::read_dir) else {
        return;
    };
    for path in entries.flatten().map(|entry| entry.path()).filter(|path| is_abandoned(path)) {
        remove_owned(&path);
    }
}

fn is_abandoned(path: &Path) -> bool {
    let name = path.file_name().and_then(|name| name.to_str()).unwrap_or_default();
    let mut parts = name.rsplitn(3, '-');
    let (Some(number), Some(pid), Some(_kind)) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    let Some(pid) = pid.parse::<i32>().ok().filter(|pid| *pid > 0 && number.parse::<u32>().is_ok()) else {
        return false;
    };
    let ours = std::fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_dir() && metadata.uid() == unsafe { libc::geteuid() });
    let ended = unsafe { libc::kill(pid, 0) } != 0 && io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH);
    ours && ended
}

pub fn shutdown() {
    drop(stop_all());
}

extern "C" fn received(signal: i32) {
    let byte = u8::try_from(signal).unwrap_or(u8::MAX);
    unsafe { libc::write(SIGNAL_PIPE.load(Ordering::Relaxed), (&raw const byte).cast(), 1) };
}

fn stop_all() -> MutexGuard<'static, Owned> {
    let owned = owned();
    for pid in &owned.groups {
        signal_group(*pid, libc::SIGTERM);
    }
    let deadline = Instant::now() + STOP_TIME;
    while owned.groups.iter().any(|pid| running(*pid)) && Instant::now() < deadline {
        thread::sleep(POLL);
    }
    for pid in &owned.groups {
        signal_group(*pid, libc::SIGKILL);
    }
    for directory in &owned.directories {
        remove_owned(directory);
    }
    owned
}

fn signal_group(pid: u32, signal: i32) {
    if unreaped(pid)
        && let Ok(group) = i32::try_from(pid)
    {
        unsafe { libc::kill(-group, signal) };
    }
}

fn unreaped(pid: u32) -> bool {
    exited_pid(pid).is_some()
}

pub(crate) fn running(pid: u32) -> bool {
    exited_pid(pid) == Some(0)
}

fn exited_pid(pid: u32) -> Option<i32> {
    let mut info: libc::siginfo_t = unsafe { std::mem::zeroed() };
    let found = unsafe { libc::waitid(libc::P_PID, pid, &raw mut info, libc::WEXITED | libc::WNOHANG | libc::WNOWAIT) } == 0;
    found.then(|| unsafe { info.si_pid() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::{Error, Result, caught};

    const GUARDED: &str = "TWA_TEST_GUARDED";

    #[test]
    fn panic_of_one_job_does_not_end_the_other_jobs() {
        if std::env::var_os(GUARDED).is_some() {
            guard();
            let first: Result<()> = caught(|| panic!("first"));
            println!("{first:?} {:?}", caught(|| Ok("second")));
            return;
        }
        let output = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "--nocapture", "children::tests::panic_of_one_job_does_not_end_the_other_jobs"])
            .env(GUARDED, "1")
            .output()
            .unwrap();
        let text = "The tool stops with an internal error: first. Report this error together with the input that causes it.";
        let expected = format!("{:?} {:?}", Err::<(), _>(Error::Project(text.into())), Ok::<_, Error>("second"));

        assert_eq!(
            (output.status.code(), String::from_utf8(output.stdout).unwrap().lines().find(|line| line.starts_with("Err("))),
            (Some(0), Some(expected.as_str()))
        );
    }
}
