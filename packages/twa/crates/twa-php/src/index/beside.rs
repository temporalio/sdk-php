use super::Index;
use super::files::php_files;
use super::listing::Listing;
use super::source::Source;
use std::collections::HashSet;
use std::path::Path;
use std::rc::Rc;

impl Index {
    pub(super) fn beside(&self, class: &str) -> Vec<Source> {
        let key = class.to_ascii_lowercase();
        let folders = self.autoload.folders(class);
        let listings = folders.iter().map(|(folder, origin)| {
            let known = self.folders.borrow().get(folder).cloned();
            known.unwrap_or_else(|| {
                let files = php_files(folder, &|path: &Path| !path.is_dir());
                let listing = Rc::new(Listing::of(files.iter().map(|path| self.source(path, origin.clone())).collect()));
                self.folders.borrow_mut().insert(folder.clone(), listing.clone());

                listing
            })
        });
        let mut paths = HashSet::new();
        let sources = listings.flat_map(|listing| listing.class(&key).into_iter().cloned().collect::<Vec<_>>());

        sources.filter(|source| paths.insert(source.path.clone())).collect()
    }
}
