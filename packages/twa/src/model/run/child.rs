use crate::model::table::MODULE;
use everystate::{NativeHost, exit_now, run_cli, set_stack_limit};
use std::convert::Infallible;
use std::io::{self, Write};
use std::path::Path;
use std::rc::Rc;
use std::thread;

pub const CHECK_ONE_MODEL: &str = "--check-one-model";
const STACK: usize = 1 << 30;
const STACK_RESERVE: usize = 1 << 26;

pub fn check_one_model(folder: &str) -> io::Result<Infallible> {
    let file = |extension: &str| {
        let path = Path::new(folder).join(MODULE).with_extension(extension);
        path.to_string_lossy().into_owned()
    };
    let options = ["-json", "-deadlock", "-config"].map(str::to_string);
    let arguments = [options.as_slice(), &[file("cfg"), file("tla")]].concat();
    let check = move || {
        set_stack_limit(STACK - STACK_RESERVE);
        let code = run_cli(&arguments, Rc::new(NativeHost), &[]);
        let _ = io::stdout().flush();
        exit_now(code)
    };
    let thread = thread::Builder::new().stack_size(STACK).spawn(check)?;
    let _ = thread.join();
    Err(io::Error::other("the check of a model stopped"))
}
