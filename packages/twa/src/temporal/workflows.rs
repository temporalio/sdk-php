use crate::php::Project;
use crate::program::Workflows;
use std::collections::{BTreeMap, BTreeSet};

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
