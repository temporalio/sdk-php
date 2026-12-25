use crate::graph::FunctionId;
use crate::php::Project;
use std::collections::{BTreeMap, BTreeSet};

pub struct Workflows {
    pub count: usize,
    pub roots: BTreeMap<FunctionId, BTreeSet<FunctionId>>,
}

pub fn workflows(project: &Project) -> Workflows {
    let classes: BTreeSet<_> = project.starts.iter().map(|start| start.class).collect();
    let mut roots = BTreeMap::<_, BTreeSet<_>>::new();
    for start in &project.starts {
        roots.entry(start.method).or_default().insert(start.row);
    }
    Workflows {
        count: classes.len(),
        roots,
    }
}
