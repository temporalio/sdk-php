use crate::project::project;
use twa_php::versions::Versions;

fn versions(constraint: &str) -> Versions {
    project(&[("composer.json", &format!(r#"{{"require": {{"php": "{constraint}"}}}}"#))]).versions()
}

#[test]
fn a_project_without_a_constraint_has_all_versions() {
    assert_eq!(project(&[("composer.json", "{}")]).versions(), Versions::ALL);
}

#[test]
fn a_caret_permits_the_later_versions() {
    assert_eq!(versions("^8.3"), Versions::since(3));
    assert_eq!(versions("^8.3.4"), Versions::since(3));
    assert_eq!(versions("^8.1"), Versions::ALL);
}

#[test]
fn a_tilde_permits_the_last_number_to_change() {
    assert_eq!(versions("~8.3"), Versions::since(3));
    assert_eq!(versions("~8.3.0"), Versions::only(3));
}

#[test]
fn a_wild_card_permits_each_patch() {
    assert_eq!(versions("8.4.*"), Versions::only(4));
    assert_eq!(versions("8.*"), Versions::ALL);
    assert_eq!(versions("*"), Versions::ALL);
}

#[test]
fn an_exact_version_is_one_version() {
    assert_eq!(versions("8.3.12"), Versions::only(3));
}

#[test]
fn the_parts_of_a_range_apply_together() {
    assert_eq!(versions(">=8.2 <8.4"), Versions::before(4));
    assert_eq!(versions(">= 8.2, <= 8.4.0"), Versions::before(5));
    assert_eq!(versions("8.3 - 8.4"), Versions::since(3) & Versions::before(5));
    assert_eq!(versions(">=8.2 !=8.3.*"), Versions::only(2) | Versions::since(4));
}

#[test]
fn one_of_several_ranges_is_sufficient() {
    assert_eq!(versions("~8.2.0 || ~8.4.0"), Versions::only(2) | Versions::only(4));
    assert_eq!(versions("^7.4|^8.4"), Versions::since(4));
}

#[test]
fn a_constraint_without_a_known_version_permits_all() {
    assert_eq!(versions("^7.4"), Versions::ALL);
    assert_eq!(versions("latest"), Versions::ALL);
}
