use std::path::{Path, PathBuf};

pub(crate) fn walk(root: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut files = vec![];
    let mut pending = vec![root.to_path_buf()];
    while let Some(path) = pending.pop() {
        if path.is_dir() {
            for entry in std::fs::read_dir(&path)? {
                let entry = entry?;
                if !entry.file_type()?.is_symlink() {
                    pending.push(entry.path());
                }
            }
        } else if path.is_file() {
            files.push(path);
        }
    }
    files.sort();

    Ok(files)
}

pub(super) fn scan(path: &Path, is_own: bool, files: &mut Vec<(PathBuf, bool)>) {
    let found = walk(path).unwrap_or_default().into_iter().filter(|path| path.extension().is_some_and(|extension| extension == "php" || extension == "inc"));
    files.extend(found.map(|path| (path, is_own)));
}
