use crate::graph::{Constant, FunctionId, Key, Row, Site};
use crate::hash::Map;
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NameId(u32);

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum NameKey {
    Constant(Constant),
    Function(FunctionId),
    Visit(Site, u32),
    Part(NameId, Key),
    Row(usize, Rc<[NameId]>),
}

#[derive(Debug, Default)]
pub struct Names {
    ids: Map<Rc<NameKey>, NameId>,
    keys: Vec<Rc<NameKey>>,
    rows: Map<usize, Rc<Row>>,
}

impl Names {
    pub fn constant(&mut self, constant: &Constant) -> NameId {
        self.id(NameKey::Constant(constant.clone()))
    }

    pub fn function(&mut self, function: FunctionId) -> NameId {
        self.id(NameKey::Function(function))
    }

    pub fn visit(&mut self, site: Site, part: u32) -> NameId {
        self.id(NameKey::Visit(site, part))
    }

    pub fn part(&mut self, whole: NameId, key: &Key) -> NameId {
        self.id(NameKey::Part(whole, key.clone()))
    }

    pub fn row(&mut self, row: &Rc<Row>, operands: &[NameId]) -> NameId {
        self.rows.entry(row.number).or_insert_with(|| row.clone());

        self.id(NameKey::Row(row.number, operands.into()))
    }

    pub fn known_row(&self, number: usize) -> &Rc<Row> {
        &self.rows[&number]
    }

    pub fn key(&self, name: NameId) -> &Rc<NameKey> {
        &self.keys[name.0 as usize]
    }

    fn id(&mut self, key: NameKey) -> NameId {
        if let Some(id) = self.ids.get(&key) {
            return *id;
        }
        let id = NameId(u32::try_from(self.keys.len()).expect("fewer than 2^32 names"));
        let key = Rc::new(key);
        self.keys.push(key.clone());
        self.ids.insert(key, id);

        id
    }
}
