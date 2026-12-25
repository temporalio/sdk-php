use super::Index;
use crate::comment::Claims;
use std::rc::Rc;
use twa_ir::graph::Name;

impl Index {
    pub fn claims(&self, path: &Name) -> Rc<Claims> {
        if let Some(known) = self.claims.borrow().get(path) {
            return known.clone();
        }
        let text = std::fs::read(self.directory.join(&**path)).unwrap_or_default();
        let claims = Rc::new(Claims::read(&text, path));
        self.claims.borrow_mut().insert(path.clone(), claims.clone());

        claims
    }
}
