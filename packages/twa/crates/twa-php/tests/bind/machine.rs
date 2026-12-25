use crate::project::php;
use crate::result::{NoLibrary, of};
use std::collections::BTreeSet;
use twa_ir::effect::Read;
use twa_ir::graph::{Base, End, Instruction, Nothing, Step};
use twa_ir::values::{Engine, Entry, Observer, Spot, View};
use twa_php::bind::{Bind, Global};
use twa_php::language::constant_read;

#[derive(Default)]
struct Loaded(BTreeSet<String>);

impl Observer for Loaded {
    fn step(&mut self, _: Spot, step: &Step<Nothing>, _: &dyn View) {
        if let Instruction::Load(place, _) = &step.instruction
            && let Base::Global(name) = &place.base
            && let Some(Global::Constant(name)) = Global::of(name)
            && constant_read(&name) == Some(Read::Environment)
        {
            self.0.insert(name.to_string());
        }
    }

    fn end(&mut self, _: Spot, _: &End, _: &dyn View) {}
}

fn loaded(text: &str) -> Vec<String> {
    let project = php(text);
    let bind = Bind::new(&project, &NoLibrary);
    let function = project.function("f").unwrap();
    let mut engine = Engine::new(&bind, &[Entry { function, receiver: None, arguments: vec![], is_apart: false }]);

    engine.ask(Loaded::default()).0.into_iter().collect()
}

#[test]
fn a_constant_of_the_machine_is_loaded() {
    assert_eq!(loaded("function f() { return [PHP_VERSION_ID, \\PHP_OS, E_ALL, PHP_INT_SIZE, PHP_INT_MAX]; }"), ["PHP_INT_SIZE", "PHP_OS", "PHP_VERSION_ID"]);
}

#[test]
fn a_constant_of_an_extension_is_loaded() {
    assert_eq!(loaded("function f() { return [SODIUM_LIBRARY_VERSION, Imagick::IMAGICK_EXTVER]; }"), ["Imagick::IMAGICK_EXTVER", "SODIUM_LIBRARY_VERSION"]);
}

#[test]
fn a_constant_with_the_value_of_the_machine_is_loaded() {
    assert_eq!(
        loaded("const X = PHP_VERSION_ID; class A { const Y = PHP_OS; public $z = PHP_EOL; } function f() { return [X, A::Y, new A]; }"),
        ["PHP_EOL", "PHP_OS", "PHP_VERSION_ID"]
    );
}

#[test]
fn a_constant_of_the_machine_has_its_type() {
    assert_eq!(of("function f() { return PHP_VERSION_ID; }"), "int");
    assert_eq!(of("function f() { return PHP_OS_FAMILY; }"), "text");
    assert_eq!(of("function f() { return PHP_INT_SIZE; }"), "int");
    assert_eq!(of("function f() { return PHP_INT_MAX; }"), "9223372036854775807");
}

#[test]
fn a_constant_of_an_extension_has_its_type() {
    assert_eq!(of("function f() { return CURLOPT_URL; }"), "int");
    assert_eq!(of("function f() { return SODIUM_LIBRARY_VERSION; }"), "text");
}
