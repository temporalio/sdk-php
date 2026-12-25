use crate::ast::Expr;
use crate::definitions;
use crate::types::{Environment, Types};
use indexmap::IndexMap;
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;

pub type Definitions = IndexMap<String, Vec<Option<String>>>;

#[derive(Clone)]
pub struct Site {
    expressions: Vec<Expr>,
    environment: Rc<Environment>,
}

#[derive(Default)]
pub struct Sites {
    places: IndexMap<String, Vec<Option<Site>>>,
}

impl Site {
    pub fn new(expressions: &[&Expr], environment: &Rc<Environment>) -> Self {
        Self { expressions: expressions.iter().copied().cloned().collect(), environment: environment.clone() }
    }

    fn key(&self, types: &Types) -> String {
        let nodes: Vec<_> = self.expressions.iter().map(|expression| &expression.node).collect();
        let places: Vec<_> = self.expressions.iter().map(|expression| definitions::place(types, expression, &self.environment)).collect();

        format!("{:p} {nodes:?} {places:?}", Rc::as_ptr(&self.environment))
    }
}

impl Sites {
    pub fn note(&mut self, place: String, site: Option<Site>) {
        self.places.entry(place).or_default().push(site);
    }

    fn distinct(&self, types: &Types) -> IndexMap<String, &Site> {
        self.places.values().flatten().flatten().map(|site| (site.key(types), site)).collect()
    }

    pub fn definitions(&self, types: &Types, callers: &BTreeSet<String>) -> Definitions {
        let digest = |(key, site): (String, &Site)| (key, definitions::digest(types, &site.expressions, &site.environment, callers));
        let digests: HashMap<_, _> = self.distinct(types).into_iter().map(digest).collect();
        let texts = |sites: &Vec<Option<Site>>| {
            let texts: BTreeSet<_> = sites.iter().map(|site| site.as_ref().and_then(|site| digests[&site.key(types)].clone())).collect();
            texts.into_iter().collect()
        };

        self.places.iter().map(|(place, sites)| (place.clone(), texts(sites))).collect()
    }
}

#[cfg(test)]
mod tests {
    use crate::types::Types;
    use crate::{Model, ModelOptions, Project};
    use std::path::Path;

    fn definitions(for_compatible: bool) -> usize {
        let project = Project::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/php")).unwrap();
        let options = ModelOptions { matcher_keys: for_compatible, ..serde_json::from_str(r#"{"failures": {"pay": [{}]}}"#).unwrap() };

        Model::convert(&project, "App\\Failures\\KindInHelperWorkflow", &options).unwrap().definitions.len()
    }

    #[test]
    fn compatible_has_the_definitions_of_its_sites() {
        assert_eq!(definitions(true), 1);
    }

    #[test]
    fn audit_check_and_test_calculate_no_digest() {
        assert_eq!(definitions(false), 0);
    }

    fn digests(class: &str) -> usize {
        let project = Project::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/php")).unwrap();
        let options = ModelOptions { matcher_keys: true, ..serde_json::from_str(r#"{"failures": {"pay": [{}]}}"#).unwrap() };
        let types = Types::new(&project, &options);
        types.instance.replace(class.into());
        let (_, sites, _) = Model::translate(&types, class, &options, None, "Later", true).unwrap();

        sites.unwrap().distinct(&types).len()
    }

    #[test]
    fn reads_of_one_variable_share_a_digest() {
        assert_eq!(digests("App\\Failures\\SameAnswerWorkflow"), 3);
    }

    #[test]
    fn reads_of_two_definitions_have_two_digests() {
        assert_eq!(digests("App\\Failures\\RootCauseWorkflow"), 2);
    }
}
