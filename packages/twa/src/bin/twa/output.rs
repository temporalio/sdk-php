use std::fs::{File, TryLockError};
use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};
use twa::{LOCK, hold, holds};

const VENDOR: &str = "vendor";

pub(super) fn owned<T>(project: &str, output: &str, job: impl FnOnce() -> Result<T, Box<dyn std::error::Error>>) -> Result<T, Box<dyn std::error::Error>> {
    let lock_path = Path::new(output).join(LOCK);
    let unwritable = |error: std::io::Error| {
        let reason = match error.kind() {
            ErrorKind::AlreadyExists => "the path is a file".to_string(),
            ErrorKind::NotADirectory => "a part of the path is a file".to_string(),
            ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem => "the tool has no permission to write there".to_string(),
            _ => error.to_string(),
        };
        format!("The tool cannot write into the output directory {output}, because {reason}. Give an output directory that the tool can write.")
    };
    let project_directory = Path::new(project).canonicalize().ok();
    let output_directory = canonical(Path::new(output));
    let place = if project_directory.is_some() && output_directory == project_directory {
        Some("is the project directory")
    } else if let (Some(output), Some(project)) = (&output_directory, &project_directory)
        && (output.starts_with(project.join(VENDOR)) || project.join(VENDOR).canonicalize().is_ok_and(|vendor| output.starts_with(vendor)))
    {
        Some("is inside the vendor directory of the project")
    } else {
        None
    };
    if let Some(place) = place {
        return Err(format!(
            "The output directory {output} {place}. Give a separate output directory, because the tool overwrites the files there that have the names of its model files."
        )
        .into());
    }
    std::fs::create_dir_all(output).map_err(unwritable)?;
    let lock = File::create(&lock_path).map_err(unwritable)?;
    match lock.try_lock() {
        Ok(()) => {}
        Err(TryLockError::WouldBlock) => {
            return Err(format!(
                "Another twa command uses the output directory {output}. Give each command its own output directory, or wait until that command ends."
            )
            .into());
        }
        Err(TryLockError::Error(error)) => return Err(error.into()),
    }
    hold(lock);
    let result = job();
    if holds(&lock_path) {
        return result;
    }
    Err(format!("The output directory {output} went away while the command ran. Keep the output directory until the command ends.").into())
}

fn canonical(path: &Path) -> Option<PathBuf> {
    let path = std::path::absolute(path).ok()?;
    let (existing, mut result) = path.ancestors().find_map(|ancestor| Some((ancestor, ancestor.canonicalize().ok()?)))?;
    for component in path.strip_prefix(existing).ok()?.components() {
        match component {
            Component::ParentDir => {
                result.pop();
            }
            Component::Normal(name) => result.push(name),
            _ => {}
        }
    }

    Some(result)
}
