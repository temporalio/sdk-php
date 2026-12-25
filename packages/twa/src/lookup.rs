use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

type Root = (String, PathBuf);
type Found = Option<(usize, PathBuf)>;

#[derive(Clone, Default)]
pub struct Lookup(Rc<RefCell<HashMap<String, Found>>>);

impl Lookup {
    pub fn find(&self, roots: &[Root], name: &str) -> Found {
        if let Some(found) = self.0.borrow().get(name) {
            return found.clone();
        }
        let found = locate(roots, name);
        self.0.borrow_mut().insert(name.into(), found.clone());

        found
    }
}

fn locate(roots: &[Root], name: &str) -> Found {
    roots.iter().enumerate().find_map(|(index, (prefix, root))| {
        let path = root.join(format!("{}.php", name.strip_prefix(prefix.as_str())?.replace('\\', "/")));
        path.is_file().then_some((index, path))
    })
}
