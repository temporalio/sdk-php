use crate::given::colours;
use crate::projects::*;

#[test]
fn each_workflow_has_its_answers() {
    let workflows = [
        ("review", review(false)),
        ("review repaired", review(true)),
        ("lanes", lanes(false)),
        ("lanes repaired", lanes(true)),
        ("copy pages", copy_pages(false)),
        ("copy pages repaired", copy_pages(true)),
        ("catalog", catalog()),
        ("scan", scan(false)),
        ("scan repaired", scan(true)),
        ("party", party(false)),
        ("party repaired", party(true)),
        ("race", race()),
        ("cluster", cluster(false)),
        ("cluster repaired", cluster(true)),
        ("queue", queue()),
    ];
    let found = workflows.map(|(name, workflow)| (name, colours(&workflow)));
    let green = ["none", "none", "none"];
    let expected = [
        ("review", ["none", "certain", "none"]),
        ("review repaired", green),
        ("lanes", ["possible", "none", "none"]),
        ("lanes repaired", green),
        ("copy pages", ["none", "none", "certain"]),
        ("copy pages repaired", green),
        ("catalog", green),
        ("scan", ["certain", "none", "none"]),
        ("scan repaired", green),
        ("party", ["none", "none", "certain"]),
        ("party repaired", green),
        ("race", green),
        ("cluster", ["none", "certain", "none"]),
        ("cluster repaired", green),
        ("queue", ["none", "none", "certain"]),
    ];
    assert_eq!(found, expected);
}
