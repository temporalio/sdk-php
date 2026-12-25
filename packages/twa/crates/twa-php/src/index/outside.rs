use super::Index;
use super::files::php_files;
use super::listing::Listing;
use super::source::Origin;
use crate::language::Setting;
use std::path::Path;
use twa_ir::graph::{FunctionId, Name};

const SKIPPED: [&str; 5] = ["node_modules", "test", "tests", "stub", "stubs"];

impl Index {
    pub fn project_classes(&self) -> Vec<String> {
        self.outside().names()
    }

    pub fn unread_files(&self) -> Vec<(Name, String)> {
        self.outside().unread()
    }

    pub fn project_functions(&self) -> Vec<FunctionId> {
        self.outside().function_names().into_iter().filter_map(|name| self.function(name).ok()).collect()
    }

    pub fn is_removed(&self, field: &str) -> bool {
        self.outside().removes(field)
    }

    pub fn is_written(&self, setting: Setting) -> bool {
        self.outside().writes(setting)
    }

    pub(super) fn outside(&self) -> &Listing {
        self.outside.get_or_init(|| {
            let is_own = |path: &Path| path != self.autoload.vendor;
            let is_wanted = |path: &Path| is_own(path) && !(path.is_dir() && (is_skipped(path) || path.join("composer.json").exists()));
            let mut files = php_files(&self.directory, &is_wanted);
            files.extend(self.autoload.project_folders().flat_map(|folder| php_files(folder, &is_own)));
            files.extend(self.autoload.listed.iter().filter(|(_, origin)| *origin == Origin::Project).map(|(path, _)| path.clone()));
            files.sort();
            files.dedup();

            Listing::of(files.iter().map(|path| self.source(path, Origin::Project)).collect())
        })
    }
}

fn is_skipped(folder: &Path) -> bool {
    let name = folder.file_name().unwrap_or_default().to_string_lossy();

    name.starts_with('.') || SKIPPED.iter().any(|skipped| skipped.eq_ignore_ascii_case(&name))
}
