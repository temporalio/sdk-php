use super::Claim;
use super::hint::Names;
use mago_allocator::LocalArena;
use mago_database::file::File;
use mago_names::scope::NamespaceScope;
use mago_phpdoc_syntax::PHPDocParser;
use mago_phpdoc_syntax::cst::r#type::Type;
use mago_phpdoc_syntax::cst::{Element, TagValue};
use mago_syntax::cst::Trivia;
use twa_ir::graph::Name;

#[derive(Default)]
pub(super) struct Tags {
    pub result: Option<Claim>,
    pub methods: Vec<(String, Claim)>,
    pub names: Vec<Name>,
}

impl Tags {
    pub fn read(comment: &Trivia<'_>, file: &File, scope: &NamespaceScope, outer: &[Name]) -> Self {
        let arena = LocalArena::new();
        let document = PHPDocParser::parse_without_trivia(&arena, comment.value, comment.span);
        let values = || document.elements.iter().filter_map(|element| if let Element::Tag(tag) = element { Some(&tag.value) } else { None });
        let mut tags = Self { names: outer.to_vec(), ..Self::default() };
        tags.names.extend(values().filter_map(local_name).map(|name| String::from_utf8_lossy(name).into()));
        let names = Names { scope, local: &tags.names };
        let claim = |hint: &Type<'_>, tag, start: u32| Claim { hint: names.hint(hint), tag, line: file.line_number(start) + 1 };
        let mut methods = vec![];
        for value in values() {
            let start = mago_span::HasSpan::span(value).start.offset;
            match value {
                TagValue::Return(own) => tags.result = tags.result.or_else(|| Some(claim(own.r#type, "@return", start))),
                TagValue::Method(own) => {
                    if let Some(hint) = own.return_type {
                        methods.push((text(own.name.value), claim(hint, "@method", start)));
                    }
                }
                _ => {}
            }
        }

        Self { methods, ..tags }
    }
}

fn local_name<'a>(value: &TagValue<'a>) -> Option<&'a [u8]> {
    match value {
        TagValue::Template(own) => Some(own.name.value),
        TagValue::TypeAlias(own) => Some(own.alias.value),
        TagValue::TypeAliasImport(own) => Some(own.imported_as.as_ref().map_or(own.imported_alias.value, |own| own.local.value)),
        _ => None,
    }
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}
