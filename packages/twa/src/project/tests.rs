use super::Project;
use std::path::Path;

#[test]
fn built_in_types_do_not_load_listed_files() {
    let project = Project::open(Path::new("tests/php/audit")).unwrap();
    for name in [
        "Throwable",
        "Exception",
        "Error",
        "Stringable",
        "Countable",
        "Traversable",
        "Iterator",
        "IteratorAggregate",
        "ArrayAccess",
        "JsonSerializable",
        "UnitEnum",
        "BackedEnum",
        "DateTimeInterface",
    ] {
        project.find(name).unwrap();
        project.is_own(name);
    }
    assert!(project.index.listing.get().is_none());
}

#[test]
fn projects_of_one_index_read_the_listed_files_once() {
    let project = Project::open(Path::new("tests/php/audit")).unwrap();
    Project::from_index(project.index()).is_own("Example\\Unknown");
    assert!(project.index.listing.get().is_some());
}

#[test]
fn a_listed_class_is_found_by_a_name_in_another_case() {
    let directory = crate::children::directory("project").unwrap();
    std::fs::create_dir_all(directory.join("lib")).unwrap();
    std::fs::write(directory.join("composer.json"), r#"{"autoload": {"classmap": ["lib"]}}"#).unwrap();
    std::fs::write(directory.join("lib/Listed.php"), "<?php\nnamespace Example;\nfinal class Listed {}\n").unwrap();
    let project = Project::open(&directory).unwrap();
    let found = (project.find("example\\LISTED").unwrap().map(|class| class.name.clone()), project.is_own("EXAMPLE\\listed"));
    crate::children::remove(&directory);

    assert_eq!(found, (Some("Example\\Listed".to_string()), true));
}

fn lookup_after(change: impl Fn(&Path), first: &str) -> (bool, bool) {
    let directory = crate::children::directory("lookup").unwrap();
    std::fs::write(directory.join("composer.json"), r#"{"autoload": {"psr-4": {"App\\": ""}}}"#).unwrap();
    std::fs::write(directory.join("Known.php"), "<?php\nnamespace App;\nfinal class Known {}\n").unwrap();
    let project = Project::open(&directory).unwrap();
    let before = project.path(first).unwrap().is_some();
    change(&directory);
    let after = project.path(first).unwrap().is_some();
    crate::children::remove(&directory);

    (before, after)
}

#[test]
fn lookup_of_a_class_asks_the_disk_once() {
    assert_eq!(lookup_after(|directory| std::fs::remove_file(directory.join("Known.php")).unwrap(), "App\\Known"), (true, true));
}

#[test]
fn class_outside_the_autoload_is_known_after_the_first_lookup() {
    let directory = crate::children::directory("lookup-outside").unwrap();
    std::fs::create_dir(directory.join("steps")).unwrap();
    std::fs::write(directory.join("composer.json"), r#"{"autoload": {"psr-4": {"App\\": "src"}}}"#).unwrap();
    std::fs::write(directory.join("steps/all.php"), "<?php\nnamespace Steps;\nfinal class Known {}\n").unwrap();
    let project = Project::open(&directory).unwrap();
    let before = project.path("Steps\\Known").unwrap();
    std::fs::remove_file(directory.join("steps/all.php")).unwrap();
    let after = project.path("Steps\\Known").unwrap();
    crate::children::remove(&directory);

    assert_eq!(before, Some(directory.join("steps/all.php")));
    assert_eq!(after, before);
}

#[test]
fn lookup_of_a_missing_class_asks_the_disk_once() {
    assert_eq!(lookup_after(|directory| std::fs::write(directory.join("Late.php"), "<?php").unwrap(), "App\\Late"), (false, false));
}

#[test]
fn built_in_parents() {
    let project = Project::open(Path::new("tests/php/audit")).unwrap();
    let pairs = [
        ("Exception", "Stringable"),
        ("Error", "Stringable"),
        ("Iterator", "Traversable"),
        ("IteratorAggregate", "Traversable"),
        ("BackedEnum", "UnitEnum"),
        ("UnitEnum", "BackedEnum"),
    ];
    assert_eq!(pairs.map(|(class, parent)| project.is_a(class, parent).unwrap()), [true, true, true, true, true, false]);
}
