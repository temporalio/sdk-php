use super::items::items;
use super::magic::{COUNT, JSON_SERIALIZE, Magic, SERIALIZE, TO_STRING};
use super::text::is_text;
use crate::php::body::Body;
use crate::php::callees::Callees;
use crate::php::parameter::position;
use crate::php::types::atoms;
use mago_codex::ttype::atomic::TAtomic;
use mago_syntax::cst::{Argument, ArgumentList, DeclareItem, Expression, Literal};
use mago_word::Word;

const STRICT_TYPES: &[u8] = b"strict_types";

impl<'c, 'arena> Body<'c, 'arena> {
    pub(super) fn declare(&mut self, item: &DeclareItem) {
        self.is_strict |= item.name.value.eq_ignore_ascii_case(STRICT_TYPES)
            && matches!(
                item.value.unparenthesized(),
                Expression::Literal(Literal::Integer(number)) if number.value == Some(1)
            );
    }

    pub(in crate::php) fn implicit_of_arguments(
        &mut self,
        target: &Callees,
        list: &'arena ArgumentList<'arena>,
    ) {
        let native = self.name_of_native(target);
        let magic = native.as_deref().and_then(magic_of_items);
        let parameters = self.parameters(target);
        for (index, argument) in list.arguments.iter().enumerate() {
            let value = argument.value();
            let name = match argument {
                Argument::Named(argument) => Some(argument.name.value),
                Argument::Positional(_) => None,
            };
            let position = position(parameters, index, name);
            let parameter = position.and_then(|position| parameters.get(position));
            if argument.is_unpacked() {
                self.walk_items(value);
            } else if let Some(magic) = magic {
                let kinds = self.kinds(value).into_iter().flat_map(items);
                self.call_magic_of(value, &kinds.collect::<Vec<_>>(), magic);
            } else if let Some(declared) =
                parameter.and_then(|parameter| parameter.type_declaration_metadata.as_ref())
            {
                self.convert(value, &atoms(&declared.type_union), native.is_some());
            }
        }
    }

    fn name_of_native(&self, target: &Callees) -> Option<String> {
        let functions = self.classes.functions;
        let function = target.first()?;
        let is_native = functions.row(function).place.is_none();
        let name = functions.name_of(function).filter(|_| is_native);
        name.map(|(_, name)| name.to_string())
    }

    fn convert(
        &mut self,
        value: &'arena Expression<'arena>,
        declared: &[&TAtomic],
        is_native: bool,
    ) {
        let is_a = |interface: &[u8]| {
            let mut names = declared.iter().filter_map(|atomic| name_of_class(atomic));
            names.any(|name| self.is_instance(name, interface))
        };
        let is_iterable = declared
            .iter()
            .any(|atomic| matches!(atomic, TAtomic::Iterable(_)));
        if is_native && (is_iterable || is_a(b"Traversable")) {
            self.walk_items(value);
        } else if is_native && is_a(b"Countable") {
            self.call_magic(value, COUNT);
        } else if !self.is_strict && declared.iter().any(|atomic| is_text(atomic)) {
            let kinds = self.kinds(value).into_iter();
            let kinds = kinds.filter(|given| !self.accepts(declared, given));
            self.call_magic_of(value, &kinds.collect::<Vec<_>>(), TO_STRING);
        }
    }

    fn accepts(&self, declared: &[&TAtomic], given: &TAtomic) -> bool {
        let given = name_of_class(given);
        declared.iter().any(|declared| match declared {
            TAtomic::Object(_) => match name_of_class(declared).zip(given) {
                Some((declared, given)) => self.is_instance(given, declared.as_bytes()),
                None => true,
            },
            TAtomic::Mixed(_) | TAtomic::Callable(_) => true,
            _ => false,
        })
    }

    fn is_instance(&self, class: Word, of: &[u8]) -> bool {
        let codebase = self.classes.codebase;
        codebase.is_instance_of(class.as_bytes(), of)
    }
}

fn name_of_class(atomic: &TAtomic) -> Option<Word> {
    match atomic {
        TAtomic::Object(object) => object.get_name(),
        _ => None,
    }
}

fn magic_of_items(function: &str) -> Option<Magic> {
    match function {
        "json_encode" => Some(JSON_SERIALIZE),
        "serialize" => Some(SERIALIZE),
        "array_combine" | "array_diff" | "array_unique" | "file_put_contents" | "implode"
        | "join" | "preg_replace" | "printf" | "sprintf" | "str_replace" | "strtr" | "strval"
        | "vsprintf" => Some(TO_STRING),
        _ => None,
    }
}
