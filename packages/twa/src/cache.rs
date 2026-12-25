use crate::children;
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fs::File;
use std::io::{self, Write};
use std::os::unix::fs::MetadataExt;
use std::os::unix::process::ExitStatusExt;
use std::path::Path;
use std::process::{Command, ExitStatus, Output, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

pub(crate) const DIRECTORY: &str = "cache";
pub const LOCK: &str = ".lock";
const ANSWER_EXITS: [i32; 8] = [0, 10, 11, 12, 13, 14, 75, 76];
const EXIT_SHIFT: i32 = 8;
const STOP: &str = ".stop";
const POLL: Duration = Duration::from_millis(5);
const NO_VERSION: &str = "The command everystate -version ended with an error.";

static IDENTITY: OnceLock<Result<Vec<u8>, (io::ErrorKind, String)>> = OnceLock::new();
static NEXT: AtomicU32 = AtomicU32::new(0);
static HELD: Mutex<Option<File>> = Mutex::new(None);

pub fn hold(lock: File) {
    *HELD.lock().unwrap_or_else(PoisonError::into_inner) = Some(lock);
}

pub fn holds(path: &Path) -> bool {
    let held = HELD.lock().unwrap_or_else(PoisonError::into_inner);
    match (held.as_ref().map(File::metadata), std::fs::metadata(path)) {
        (Some(Ok(held)), Ok(present)) => (held.dev(), held.ino()) == (present.dev(), present.ino()),
        _ => false,
    }
}

pub(crate) fn key(directory: &Path, module: &str, parts: &[&[u8]]) -> io::Result<String> {
    let mut hasher = Sha256::new();
    let identity = IDENTITY.get_or_init(|| identity(directory).map_err(|error| (error.kind(), error.to_string())));
    hasher.update(identity.clone().map_err(|(kind, text)| io::Error::new(kind, text))?);
    for part in parts {
        add(&mut hasher, part);
    }
    let mut pending = vec![module.to_string()];
    let mut seen = HashSet::new();
    while let Some(name) = pending.pop() {
        if !seen.insert(name.clone()) {
            continue;
        }
        let text = match std::fs::read_to_string(directory.join(format!("{name}.tla"))) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error),
        };
        add(&mut hasher, name.as_bytes());
        add(&mut hasher, text.as_bytes());
        pending.extend(imported(&text));
    }

    Ok(hasher.finalize().iter().map(|byte| format!("{byte:02x}")).collect())
}

pub(crate) struct Stop {
    pub(crate) status: String,
    pub(crate) time: Duration,
    pub(crate) memory: u64,
}

fn file(path: &Path) -> Option<Vec<u8>> {
    std::fs::symlink_metadata(path).ok()?.is_file().then(|| std::fs::read(path).ok())?
}

pub(crate) fn read_stop(cache: &Path, key: &str) -> Option<Stop> {
    let text = String::from_utf8(file(&cache.join(format!("{key}{STOP}")))?).ok()?;
    let [status, time, memory] = <[&str; 3]>::try_from(text.split(' ').collect::<Vec<_>>()).ok()?;

    Some(Stop { status: status.into(), time: Duration::from_millis(time.parse().ok()?), memory: memory.parse().ok()? })
}

pub(crate) fn store_stop(cache: &Path, key: &str, stop: &Stop) {
    let _ = put(cache, &format!("{key}{STOP}"), &[format!("{} {} {}", stop.status, stop.time.as_millis(), stop.memory).as_bytes()]);
}

pub(crate) fn read(cache: &Path, key: &str) -> Option<(Output, Duration)> {
    let mut stdout = file(&cache.join(key))?;
    let end = stdout.iter().position(|byte| *byte == b'\n')?;
    let header = String::from_utf8(stdout.drain(..=end).collect()).ok()?;
    let [stored, code, time, length, rest] = <[&str; 5]>::try_from(header.trim_end().split(' ').collect::<Vec<_>>()).ok()?;
    let length: usize = length.parse().ok()?;
    if stored != key || length.checked_add(rest.parse().ok()?)? != stdout.len() {
        return None;
    }
    let stderr = stdout.split_off(length);

    let time = Duration::from_millis(time.parse().ok()?);

    Some((Output { status: ExitStatus::from_raw(code.parse::<i32>().ok()? << EXIT_SHIFT), stdout, stderr }, time))
}

pub(crate) fn store(cache: &Path, key: &str, output: &Output, time: Duration) {
    if let Some(code) = output.status.code().filter(|code| ANSWER_EXITS.contains(code)) {
        let _ = put(
            cache,
            key,
            &[format!("{key} {code} {} {} {}\n", time.as_millis(), output.stdout.len(), output.stderr.len()).as_bytes(), &output.stdout, &output.stderr],
        );
    }
}

pub(crate) fn put(cache: &Path, name: &str, parts: &[&[u8]]) -> io::Result<()> {
    if let Err(error) = std::fs::create_dir(cache)
        && error.kind() != io::ErrorKind::AlreadyExists
    {
        return Err(error);
    }
    let partial = cache.join(format!("{name}.{}.{}.partial", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    let mut file = std::fs::File::create(&partial)?;
    for part in parts {
        file.write_all(part)?;
    }

    std::fs::rename(partial, cache.join(name))
}

fn identity(directory: &Path) -> io::Result<Vec<u8>> {
    match version(directory) {
        Err(error) if error.kind() == io::ErrorKind::TimedOut => version(directory),
        version => version,
    }
}

fn version(directory: &Path) -> io::Result<Vec<u8>> {
    let mut hasher = Sha256::new();
    let mut child = children::spawn(Command::new("everystate").arg("-version").current_dir(directory).stdout(Stdio::piped()).stderr(Stdio::piped()))?;
    let deadline = Instant::now() + children::START_TIME;
    while child.try_wait()?.is_none() {
        if Instant::now() >= deadline {
            children::kill(&mut child);
            return Err(io::ErrorKind::TimedOut.into());
        }
        thread::sleep(POLL);
    }
    let version = child.wait_with_output()?;
    if !version.status.success() {
        return Err(io::Error::other(NO_VERSION));
    }
    add(&mut hasher, &version.stdout);
    add(&mut hasher, &version.stderr);

    Ok(hasher.finalize().to_vec())
}

fn add(hasher: &mut Sha256, part: &[u8]) {
    hasher.update(part.len().to_le_bytes());
    hasher.update(part);
}

fn imported(text: &str) -> Vec<String> {
    let mut names = vec![];
    for line in text.lines() {
        if let Some(list) = line.strip_prefix("EXTENDS ") {
            names.extend(list.split(',').map(|name| name.trim().to_string()));
        }
        for rest in line.split("INSTANCE ").skip(1) {
            names.extend(rest.split(|character: char| !(character.is_alphanumeric() || character == '_')).next().map(str::to_string));
        }
    }

    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_finished_search_is_stored() {
        let cache = children::directory("cache").unwrap();
        let statuses = [(0, 0), (12, 0), (13, 0), (75, 0), (76, 0), (1, 0), (150, 0), (255, 0), (0, libc::SIGKILL)];
        let stored: Vec<bool> = statuses
            .iter()
            .map(|&(code, signal)| {
                let key = format!("{code}-{signal}");
                let output = Output { status: ExitStatus::from_raw((code << EXIT_SHIFT) | signal), stdout: b"{}".to_vec(), stderr: vec![] };
                store(&cache, &key, &output, Duration::ZERO);
                read(&cache, &key).is_some()
            })
            .collect();
        children::remove(&cache);

        assert_eq!(stored, [true, true, true, true, true, false, false, false, false]);
    }

    #[test]
    fn a_store_does_not_make_an_output_directory_that_went_away() {
        let temp = children::directory("cache").unwrap();
        let output = temp.join("output");
        store(&output.join(DIRECTORY), "entry", &Output { status: ExitStatus::from_raw(0), stdout: b"{}".to_vec(), stderr: vec![] }, Duration::ZERO);
        let made = output.exists();
        children::remove(&temp);

        assert!(!made);
    }

    fn after(stored: &str, change: impl FnOnce(&Path)) -> Option<Output> {
        let cache = children::directory("cache").unwrap();
        store(&cache, stored, &Output { status: ExitStatus::from_raw(0), stdout: b"{}".to_vec(), stderr: vec![] }, Duration::ZERO);
        change(&cache);
        let found = read(&cache, "asked").map(|(output, _)| output);
        children::remove(&cache);

        found
    }

    fn rewrite(cache: &Path, change: impl FnOnce(&mut Vec<u8>)) {
        let mut bytes = std::fs::read(cache.join("asked")).unwrap();
        change(&mut bytes);
        std::fs::write(cache.join("asked"), bytes).unwrap();
    }

    #[test]
    fn an_entry_under_another_key_is_a_miss() {
        assert!(
            after("other", |cache| {
                std::fs::copy(cache.join("other"), cache.join("asked")).unwrap();
            })
            .is_none()
        );
    }

    #[test]
    fn a_truncated_entry_is_a_miss() {
        assert!(after("asked", |cache| rewrite(cache, |bytes| bytes.truncate(bytes.len() - 1))).is_none());
    }

    #[test]
    fn an_entry_with_more_bytes_is_a_miss() {
        assert!(after("asked", |cache| rewrite(cache, |bytes| bytes.push(b'!'))).is_none());
    }

    #[test]
    fn a_linked_entry_is_a_miss() {
        let link = |cache: &Path| {
            std::fs::rename(cache.join("asked"), cache.join("target")).unwrap();
            std::os::unix::fs::symlink(cache.join("target"), cache.join("asked")).unwrap();
        };
        assert!(after("asked", link).is_none());
    }
}
