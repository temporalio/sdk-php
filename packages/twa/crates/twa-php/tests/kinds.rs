use mago_allocator::LocalArena;
use mago_database::file::File;
use mago_syntax::cst::{Node, NodeKind};
use mago_syntax::parser::parse_file;
use std::collections::BTreeSet;
use strum::IntoEnumIterator;
use twa_php::declaration::{ClassDeclaration, Declaration};
use twa_php::kinds::UNKNOWN;
use twa_php::late::{Instruction, Late};
use twa_php::source::{Compiled, Problem, compile};

const SOURCES: [(&str, &[u8]); 3] = [
    ("expressions.php", include_bytes!("kinds/expressions.php")),
    ("statements.php", include_bytes!("kinds/statements.php")),
    ("classes.php", include_bytes!("kinds/classes.php")),
];

fn compiled(name: &str, source: &[u8]) -> Compiled {
    match compile(source, &name.into(), 0) {
        Ok(compiled) => compiled,
        Err(Problem::Unknown(line, reason) | Problem::Fatal(line, reason) | Problem::Parse(line, reason)) => panic!("{name}:{line}: {reason}"),
    }
}

fn instructions(compiled: &Compiled) -> impl Iterator<Item = &Instruction> {
    compiled.functions.iter().flat_map(|function| &function.routine.blocks).flat_map(|block| &block.steps).map(|step| &step.instruction)
}

fn classes(compiled: &Compiled) -> impl Iterator<Item = &ClassDeclaration> {
    instructions(compiled).filter_map(|instruction| match instruction {
        Instruction::Late(Late::Declare(declaration, _)) => match &**declaration {
            Declaration::Class(class) | Declaration::EarlyClass(class) => Some(&**class),
            _ => None,
        },
        _ => None,
    })
}

fn visit(node: Node, kinds: &mut BTreeSet<NodeKind>) {
    kinds.insert(node.kind());
    node.visit_children(|child| visit(child, kinds));
}

fn lowered_kinds() -> BTreeSet<NodeKind> {
    let mut kinds = BTreeSet::new();
    for (name, source) in SOURCES {
        let arena = LocalArena::new();
        let file = File::ephemeral(name.as_bytes().to_vec().into(), source.to_vec().into());
        visit(Node::Program(parse_file(&arena, &file)), &mut kinds);
        for class in classes(&compiled(name, source)) {
            if !class.aliases.is_empty() {
                kinds.insert(NodeKind::TraitUseAliasAdaptation);
            }
            if !class.precedences.is_empty() {
                kinds.insert(NodeKind::TraitUsePrecedenceAdaptation);
            }
        }
    }

    kinds
}

#[test]
fn each_kind_of_the_grammar_has_a_lowering_or_a_reason() {
    let lowered = lowered_kinds();
    let absent: Vec<_> = NodeKind::iter().filter(|kind| !lowered.contains(kind) && !UNKNOWN.iter().any(|(unknown, _)| unknown == kind)).collect();

    assert_eq!(absent, []);
}

#[test]
fn a_kind_with_a_lowering_gives_no_unknown_step() {
    for (name, source) in SOURCES {
        let compiled = compiled(name, source);
        let unknown = instructions(&compiled).filter(|instruction| matches!(instruction, Instruction::Unknown { .. })).count();

        assert_eq!(unknown, 0, "{name}");
    }
}
