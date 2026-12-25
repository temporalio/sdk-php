use std::panic::{AssertUnwindSafe, catch_unwind};

pub fn caught<T>(job: impl FnOnce() -> T) -> Result<T, String> {
    catch_unwind(AssertUnwindSafe(job)).map_err(|panic| {
        let text = panic.downcast_ref::<&str>().map(|text| text.to_string()).or_else(|| panic.downcast_ref::<String>().cloned()).unwrap_or_default();

        format!("The tool stops with an internal error: {text}. Report this error together with the input that causes it")
    })
}

#[cfg(test)]
mod tests {
    use super::caught;

    #[test]
    fn panic_of_a_job_is_its_error() {
        let result: Result<(), String> = caught(|| panic!("attempt to negate with overflow"));

        assert_eq!(
            result,
            Err("The tool stops with an internal error: attempt to negate with overflow. Report this error together with the input that causes it".to_string())
        );
    }
}
