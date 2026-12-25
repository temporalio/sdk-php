use crate::table::{Forms, Places, Risk, Table, Text};
use std::collections::BTreeSet;
use twa_ir::graph::{Constant, FunctionId, Name, Operand, Row};
use twa_php::bind::Bind;
use twa_php::declaration::{ClassKind, Visibility};
use twa_php::language::{self, Operator};

pub struct Php<'b> {
    pub bind: &'b Bind<'b>,
    pub used: &'b BTreeSet<(Name, Name)>,
}

pub fn tested_classes(row: &Row, operands: &[Operand]) -> Option<Vec<String>> {
    let name = |operand: &Operand| match operand {
        Operand::Constant(Constant::Text(name)) => String::from_utf8(name.to_vec()).ok(),
        _ => None,
    };

    (Operator::of(row) == Some(Operator::InstanceOf)).then(|| operands[1..].iter().filter_map(name).collect())
}

const TYPE_ERROR: &str = "TypeError";

impl Table for Php<'_> {
    fn text(&self, row: &Row) -> Option<Text> {
        let text = language::text(row)?;
        let risk = text.risk.map(|risk| Risk { question: risk.question, error: risk.error });

        Some(Text { value: text.value, error: text.error, risk })
    }

    fn forms(&self) -> Forms {
        let places = language::PLACES;

        Forms {
            places: Places {
                read_key: places.read_key,
                write_key: places.write_key,
                append: places.append,
                remove_key: places.remove_key,
                read_field: places.read_field,
            },
            absent: language::ABSENT,
            list: "Values({0})",
            new_list: "List({*})",
            payload: "Payload({s}, {0}, PublicFields)",
        }
    }

    fn public_fields(&self, class: &str) -> Vec<Name> {
        let Ok(class) = self.bind.index.class(class) else { return vec![] };
        let public = class.properties.values().filter(|property| property.flags.visibility == Visibility::Public && !property.flags.is_static);

        public.map(|property| property.name.clone()).collect()
    }

    fn tested_classes(&self, row: &Row, operands: &[Operand]) -> Option<Vec<String>> {
        tested_classes(row, operands)
    }

    fn is_lasting(&self, row: &Row) -> bool {
        self.bind.is_lasting(row)
    }

    fn refused(&self, row: &Row) -> Option<&'static str> {
        (row.name == Operator::Typed.row().name).then_some(TYPE_ERROR)
    }

    fn is_single(&self, class: &str) -> bool {
        self.bind.index.class(class).is_ok_and(|class| class.declaration.kind == ClassKind::Enum)
    }

    fn used_fields(&self, class: &str) -> Vec<(Name, &'static str)> {
        let Ok(own) = self.bind.index.class(class) else { return vec![] };
        let is_null = |name: &Name| own.instance_property(name).is_none() && matches!(own.method("__get"), Ok(None));
        let used = self.used.iter().filter(|(used, _)| **used == *class);

        used.map(|(_, name)| (name.clone(), if is_null(name) { "Null" } else { "Opaque" })).collect()
    }

    fn file(&self, function: FunctionId) -> Option<Name> {
        let function = self.bind.source(function);

        self.bind.made(function).is_none().then(|| self.bind.index.routine(function).signature.path.clone())
    }
}
