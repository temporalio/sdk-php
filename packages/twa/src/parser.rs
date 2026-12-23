use crate::ast::{
    Alias, Argument, Arm, At, Attribute, Case, Cast, Catch, Class, ClassKind, Constant, Expr, Function, Hint, Item, Kind, Node, Operator, Parameter, Part,
    Property, Shape, Statement, Use,
};
use crate::error::{Action, Error, MAX_NESTING, Nesting, Result, SHORTER_NESTING, read_file};
use mago_allocator::LocalArena;
use mago_database::file::File;
use mago_names::ResolvedNames;
use mago_names::resolver::NameResolver;
use mago_span::{HasSpan, Span};
use mago_syntax::cst::{self, Modifier};
use mago_syntax::error::{ParseError, SyntaxError};
use mago_syntax::parser::parse_file;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;

pub(crate) const NOT_UTF8: &str = "text that is not valid UTF-8";

pub fn parse(path: &Path, project: &Path) -> Result<(Vec<Class>, Vec<String>)> {
    let content = read_file(path)?;
    let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let arena = LocalArena::new();
    let file = File::ephemeral(name.clone().into_bytes().into(), content.into());
    let program = parse_file(&arena, &file);
    let relative: Rc<str> = path.strip_prefix(project).unwrap_or(path).to_string_lossy().into();
    readable(program, &file, &relative)?;
    let names = NameResolver::new(&arena).resolve(program);
    let mut constants = HashMap::new();
    collect_constants(program.statements.as_slice(), &names, &mut constants);
    let invalid = invalid_offsets(&file.contents, program.trivia.as_slice());
    let mut classes_spans = vec![];
    class_spans(program.statements.as_slice(), &mut classes_spans);
    let outside = invalid.iter().copied().find(|offset| !classes_spans.iter().any(|span| contains(span, *offset)));
    let lowering = Lowering {
        file: &file,
        path: relative,
        invalid,
        outside,
        names: &names,
        constants,
        trivia: program.trivia.as_slice(),
        imports: RefCell::default(),
        expanding: RefCell::default(),
        unpacked: RefCell::default(),
        nested: RefCell::default(),
        misordered: RefCell::default(),
    };
    let mut classes = Vec::new();
    let mut functions = Vec::new();
    lowering.classes(program.statements.as_slice(), &mut classes, &mut functions);
    if let Some(at) = lowering.nested.take() {
        return Err(Error::nested(&at));
    }
    if let Some((at, message)) = lowering.misordered.take() {
        return Err(Error::refused(&at, format!("PHP does not compile the call: {message}"), &Action::Do("Correct the order of the arguments")));
    }

    Ok((classes, functions))
}

pub(crate) fn readable(program: &cst::Program, file: &File, path: &str) -> Result<()> {
    if let Some(error) = program.errors.first() {
        let at = At { file: path.into(), line: file.line_number(error.span().start.offset) + 1 };
        let action = match error {
            ParseError::RecursionLimitExceeded(_) | ParseError::SyntaxError(SyntaxError::RecursionLimitExceeded(..)) => SHORTER_NESTING,
            _ => Action::Do("Correct the syntax of the file"),
        };
        return Err(Error::refused(&at, error.to_string(), &action));
    }
    let mut pending = vec![(cst::Node::Program(program), 0)];
    while let Some((node, depth)) = pending.pop() {
        if depth > MAX_NESTING {
            let mut first = node;
            while let Some(&child) = first.children().first() {
                first = child;
            }
            return Err(Error::nested(&At { file: path.into(), line: file.line_number(first.span().start.offset) + 1 }));
        }
        node.visit_children(|child| pending.push((child, depth + 1)));
    }

    Ok(())
}

struct Lowering<'a> {
    file: &'a File,
    path: Rc<str>,
    invalid: Vec<u32>,
    outside: Option<u32>,
    names: &'a ResolvedNames<'a>,
    constants: HashMap<String, &'a cst::Expression<'a>>,
    trivia: &'a [cst::Trivia<'a>],
    imports: RefCell<(String, HashMap<String, String>)>,
    expanding: RefCell<Vec<String>>,
    unpacked: RefCell<HashMap<String, usize>>,
    nested: RefCell<Option<At>>,
    misordered: RefCell<Option<(At, &'static str)>>,
}

fn spread(items: &[Option<Item>]) -> Option<Vec<Argument>> {
    let mut arguments: Vec<Argument> = vec![];
    for item in items {
        let item = item.as_ref()?;
        let name = match &item.key {
            None => None,
            Some(Expr { node: Node::String(key), .. })
                if key.parse::<i64>().is_err() && !arguments.iter().any(|argument| argument.name.as_ref() == Some(key)) =>
            {
                Some(key.clone())
            }
            Some(_) => return None,
        };
        arguments.push(Argument { name, value: item.value.clone() });
    }

    Some(arguments)
}

fn collect_constants<'a>(statements: &[cst::Statement<'a>], names: &ResolvedNames, constants: &mut HashMap<String, &'a cst::Expression<'a>>) {
    for statement in statements {
        match statement {
            cst::Statement::Namespace(namespace) => match &namespace.body {
                cst::NamespaceBody::Implicit(body) => collect_constants(body.statements.as_slice(), names, constants),
                cst::NamespaceBody::BraceDelimited(body) => collect_constants(body.statements.as_slice(), names, constants),
            },
            cst::Statement::Constant(constant) => {
                for item in constant.items.iter() {
                    constants.entry(text(names.get(&item.name)).trim_start_matches('\\').to_string()).or_insert(item.value);
                }
            }
            cst::Statement::Expression(statement) => {
                if let cst::Expression::Call(cst::Call::Function(call)) = statement.expression
                    && let cst::Expression::Identifier(function) = call.function
                    && function.last_segment().eq_ignore_ascii_case(b"define")
                    && let [cst::Argument::Positional(name), cst::Argument::Positional(value)] = call.argument_list.arguments.as_slice()
                    && let cst::Expression::Literal(cst::Literal::String(cst::LiteralString { value: Some(name), .. })) = name.value
                    && let Ok(name) = std::str::from_utf8(name)
                {
                    constants.entry(name.trim_start_matches('\\').to_string()).or_insert(value.value);
                }
            }
            _ => {}
        }
    }
}

fn invalid_offsets(content: &[u8], trivia: &[cst::Trivia]) -> Vec<u32> {
    let mut offsets = vec![];
    let mut start = 0;
    while let Err(error) = std::str::from_utf8(&content[start..]) {
        let offset = start + error.valid_up_to();
        offsets.push(offset);
        start = offset + error.error_len().unwrap_or(content.len() - offset);
    }
    offsets
        .into_iter()
        .filter_map(|offset| u32::try_from(offset).ok())
        .filter(|offset| !trivia.iter().any(|item| item.kind.is_comment() && contains(&item.span, *offset)))
        .collect()
}

fn class_spans(statements: &[cst::Statement], spans: &mut Vec<Span>) {
    for statement in statements {
        match statement {
            cst::Statement::Namespace(namespace) => class_spans(namespace.statements().as_slice(), spans),
            cst::Statement::Class(_) | cst::Statement::Interface(_) | cst::Statement::Enum(_) | cst::Statement::Trait(_) => spans.push(statement.span()),
            _ => {}
        }
    }
}

fn contains(span: &Span, offset: u32) -> bool {
    span.start.offset <= offset && offset < span.end.offset
}

fn utf8_text(bytes: &[u8]) -> Option<String> {
    std::str::from_utf8(bytes).ok().map(String::from)
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn variable(name: &[u8]) -> String {
    text(name).trim_start_matches('$').to_string()
}

impl Lowering<'_> {
    fn at(&self, node: &impl HasSpan) -> At {
        self.at_offset(node.span().start.offset)
    }

    fn at_offset(&self, offset: u32) -> At {
        At { file: self.path.clone(), line: self.file.line_number(offset) + 1 }
    }

    fn first_invalid(&self, span: &Span, bodies: &[Span]) -> Option<At> {
        let inside = self.invalid.iter().copied().find(|offset| contains(span, *offset) && !bodies.iter().any(|body| contains(body, *offset)));
        inside.or(self.outside).map(|offset| self.at_offset(offset))
    }

    fn class_name(&self, identifier: &cst::Identifier) -> String {
        let name = self.names.resolve(identifier).map_or_else(|| text(identifier.value()), text);

        name.trim_start_matches('\\').to_string()
    }

    fn classes(&self, statements: &[cst::Statement], result: &mut Vec<Class>, functions: &mut Vec<String>) {
        for statement in statements {
            match statement {
                cst::Statement::Namespace(namespace) => {
                    *self.imports.borrow_mut() = (namespace.name.as_ref().map(|name| text(name.value())).unwrap_or_default(), HashMap::new());
                    match &namespace.body {
                        cst::NamespaceBody::Implicit(body) => self.classes(body.statements.as_slice(), result, functions),
                        cst::NamespaceBody::BraceDelimited(body) => self.classes(body.statements.as_slice(), result, functions),
                    }
                }
                cst::Statement::Use(statement) => {
                    let (prefix, items): (String, Vec<&cst::UseItem>) = match &statement.items {
                        cst::UseItems::Sequence(sequence) => (String::new(), sequence.items.iter().collect()),
                        cst::UseItems::MixedList(list) => (
                            format!("{}\\", text(list.namespace.value())),
                            list.items.iter().filter(|item| item.r#type.is_none()).map(|item| &item.item).collect(),
                        ),
                        _ => (String::new(), vec![]),
                    };
                    for item in items {
                        let name = format!("{prefix}{}", text(item.name.value())).trim_start_matches('\\').to_string();
                        let alias =
                            item.alias.as_ref().map_or_else(|| name.rsplit('\\').next().unwrap_or(&name).to_string(), |alias| text(alias.identifier.value));
                        self.imports.borrow_mut().1.insert(alias.to_ascii_lowercase(), name);
                    }
                }
                cst::Statement::Function(function) => functions.push(text(self.names.get(&function.name)).trim_start_matches('\\').to_ascii_lowercase()),
                cst::Statement::Class(class) => {
                    let parents = class.extends.iter().flat_map(|extends| extends.types.iter());
                    let interfaces = class.implements.iter().flat_map(|implements| implements.types.iter());
                    let parents = parents.chain(interfaces).map(|name| self.class_name(name)).collect();
                    let mut found = self.class(ClassKind::Class, class.span(), &class.name, &class.attribute_lists, parents, &class.members);
                    found.doc_methods = self.doc_methods(class);
                    found.is_abstract = class.modifiers.iter().any(|modifier| matches!(modifier, Modifier::Abstract(_)));
                    found.is_final = class.modifiers.iter().any(|modifier| matches!(modifier, Modifier::Final(_)));
                    if class.modifiers.iter().any(|modifier| matches!(modifier, Modifier::Readonly(_))) {
                        found.properties.iter_mut().for_each(|property| property.is_readonly = true);
                    }
                    result.push(found);
                }
                cst::Statement::Interface(interface) => {
                    let parents = interface.extends.iter().flat_map(|extends| extends.types.iter()).map(|name| self.class_name(name)).collect();
                    result.push(self.class(ClassKind::Interface, interface.span(), &interface.name, &interface.attribute_lists, parents, &interface.members));
                }
                cst::Statement::Enum(item) => {
                    result.push(self.class(ClassKind::Enum, item.span(), &item.name, &item.attribute_lists, vec![], &item.members));
                }
                cst::Statement::Trait(item) => {
                    result.push(self.class(ClassKind::Trait, item.span(), &item.name, &item.attribute_lists, vec![], &item.members));
                }
                _ => {}
            }
        }
    }

    fn class(
        &self,
        kind: ClassKind,
        span: Span,
        name: &cst::LocalIdentifier,
        attributes: &cst::Sequence<cst::AttributeList>,
        parents: Vec<String>,
        members: &cst::Sequence<cst::ClassLikeMember>,
    ) -> Class {
        let mut class = Class {
            name: text(self.names.get(name)).trim_start_matches('\\').to_string(),
            file: self.path.clone(),
            line: self.at(name).line,
            kind,
            attributes: self.attributes(attributes),
            parents,
            methods: vec![],
            properties: vec![],
            constants: vec![],
            doc_methods: vec![],
            aliases: vec![],
            adaptation: None,
            is_abstract: false,
            is_final: false,
            invalid: None,
        };
        let bodies: Vec<Span> = members
            .iter()
            .filter_map(|member| match member {
                cst::ClassLikeMember::Method(cst::Method { body: cst::MethodBody::Concrete(block), .. }) => Some(block.span()),
                _ => None,
            })
            .collect();
        class.invalid = self.first_invalid(&span, &bodies);
        let mut traits = vec![];
        for member in members.iter() {
            match member {
                cst::ClassLikeMember::Method(method) => class.methods.push(Rc::new(self.method(method, &mut class.properties))),
                cst::ClassLikeMember::Property(property) => self.properties(property, &mut class.properties),
                cst::ClassLikeMember::Constant(constant) => {
                    let hint = constant.hint.as_ref().map(|hint| self.hint(hint));
                    for item in constant.items.iter() {
                        class.constants.push(Constant {
                            name: text(item.name.value),
                            hint: hint.clone(),
                            value: Some(self.expression(item.value)),
                            is_case: false,
                        });
                    }
                }
                cst::ClassLikeMember::EnumCase(case) => class.constants.push(match &case.item {
                    cst::EnumCaseItem::Unit(item) => Constant { name: text(item.name.value), hint: None, value: None, is_case: true },
                    cst::EnumCaseItem::Backed(item) => {
                        Constant { name: text(item.name.value), hint: None, value: Some(self.expression(item.value)), is_case: true }
                    }
                }),
                cst::ClassLikeMember::TraitUse(item) => {
                    traits.extend(item.trait_names.iter().map(|name| self.class_name(name)));
                    if let cst::TraitUseSpecification::Concrete(specification) = &item.specification {
                        for adaptation in specification.adaptations.iter() {
                            match adaptation {
                                cst::TraitUseAdaptation::Alias(alias) if alias.modifier.is_none() && alias.alias.is_some() => {
                                    let (source, method) = match &alias.method_reference {
                                        cst::TraitUseMethodReference::Identifier(method) => (None, method),
                                        cst::TraitUseMethodReference::Absolute(reference) => {
                                            (Some(self.class_name(&reference.trait_name)), &reference.method_name)
                                        }
                                    };
                                    let name = alias.alias.as_ref().map(|name| text(name.value)).unwrap_or_default();
                                    class.aliases.push(Alias { source, method: text(method.value), name });
                                }
                                _ => class.adaptation = Some(self.at(item)),
                            }
                        }
                    }
                }
            }
        }
        traits.append(&mut class.parents);
        class.parents = traits;

        class
    }

    fn properties(&self, property: &cst::Property, result: &mut Vec<Property>) {
        let (attributes, modifiers, hint, items, is_hooked) = match property {
            cst::Property::Plain(plain) => (&plain.attribute_lists, &plain.modifiers, &plain.hint, plain.items.iter().collect::<Vec<_>>(), false),
            cst::Property::Hooked(hooked) => (&hooked.attribute_lists, &hooked.modifiers, &hooked.hint, vec![&hooked.item], true),
        };
        for item in items {
            let (name, default) = match item {
                cst::PropertyItem::Abstract(item) => (item.variable.name, None),
                cst::PropertyItem::Concrete(item) => (item.variable.name, Some(self.expression(item.value))),
            };
            result.push(Property {
                at: self.at(property),
                name: variable(name),
                scope: String::new(),
                attributes: self.attributes(attributes),
                hint: hint.as_ref().map(|hint| self.hint(hint)),
                doc: self.doc(property).into_iter().find(|(tag, _)| tag == "@var").and_then(|(_, rest)| self.doc_type(&rest, &[]).map(|(hint, _)| hint)),
                default,
                is_public: is_public(modifiers),
                is_private: is_private(modifiers),
                is_static: modifiers.iter().any(|modifier| matches!(modifier, Modifier::Static(_))),
                is_readonly: is_readonly(modifiers),
                is_hooked,
            });
        }
    }

    fn method(&self, method: &cst::Method, properties: &mut Vec<Property>) -> Function {
        let parameters = self.parameters(&method.parameter_list);
        let doc = self.doc(method);
        for (parameter, source) in parameters.iter().zip(method.parameter_list.parameters.iter()) {
            if parameter.promoted {
                properties.push(Property {
                    at: parameter.at.clone(),
                    name: parameter.name.clone(),
                    scope: String::new(),
                    attributes: self.attributes(&source.attribute_lists),
                    hint: parameter.hint.clone(),
                    doc: self.promoted_doc(source, &doc, &parameter.name),
                    default: None,
                    is_public: is_public(&source.modifiers),
                    is_private: is_private(&source.modifiers),
                    is_static: false,
                    is_readonly: is_readonly(&source.modifiers),
                    is_hooked: false,
                });
            }
        }
        let names: Vec<String> =
            doc.iter().filter(|(tag, _)| tag == "@template").filter_map(|(_, rest)| rest.split_whitespace().next().map(String::from)).collect();
        let doc_result = doc.iter().find(|(tag, _)| tag == "@return").and_then(|(_, rest)| self.doc_type(rest, &names)).map(|(hint, _)| hint);
        let mut templates = vec![];
        for (_, rest) in doc.iter().filter(|(tag, _)| tag == "@param") {
            if let Some((Hint::Generic(kind, arguments), rest)) = self.doc_type(rest, &names)
                && kind == "class-string"
                && let [Hint::Name(template)] = arguments.as_slice()
                && let Some(parameter) = rest.split_whitespace().next()
            {
                templates.push((template.clone(), parameter.trim_start_matches('$').to_string()));
            }
        }
        let body = match &method.body {
            cst::MethodBody::Abstract(_) => None,
            cst::MethodBody::Concrete(block) => Some(self.body(block.statements.as_slice(), &parameters)),
        };

        Function {
            at: self.at(&method.name),
            shape: Shape::Method,
            name: text(method.name.value),
            attributes: self.attributes(&method.attribute_lists),
            parameters,
            uses: vec![],
            result: method.return_type_hint.as_ref().map(|hint| self.hint(&hint.hint)),
            doc_result,
            templates,
            is_abstract: body.is_none(),
            is_static: method.modifiers.iter().any(|modifier| matches!(modifier, Modifier::Static(_))),
            is_public: is_public(&method.modifiers),
            is_private: is_private(&method.modifiers),
            body: body.unwrap_or_default(),
        }
    }

    fn promoted_doc(&self, source: &cst::FunctionLikeParameter, method_doc: &[(String, String)], name: &str) -> Option<Hint> {
        let own = self.doc(source).into_iter().find(|(tag, _)| tag == "@var").and_then(|(_, rest)| self.doc_type(&rest, &[]).map(|(hint, _)| hint));
        let documented = || {
            method_doc.iter().filter(|(tag, _)| tag == "@param").find_map(|(_, rest)| {
                let (hint, rest) = self.doc_type(rest, &[])?;
                (rest.split_whitespace().next() == Some(&format!("${name}"))).then_some(hint)
            })
        };

        own.or_else(documented)
    }

    fn doc(&self, node: &impl HasSpan) -> Vec<(String, String)> {
        let Some(block) = mago_syntax::comments::docblock::get_docblock_before_position(self.trivia, node.span().start.offset) else {
            return vec![];
        };
        let Ok(block) = std::str::from_utf8(block.value) else {
            return vec![];
        };
        let lines = block
            .lines()
            .map(|line| line.trim().trim_start_matches("/**").trim_end_matches("*/").trim_start_matches('*').trim().to_string())
            .collect::<Vec<_>>();
        lines
            .into_iter()
            .filter(|line| line.starts_with('@'))
            .map(|line| match line.split_once(char::is_whitespace) {
                Some((tag, rest)) => (tag.to_string(), rest.trim().to_string()),
                None => (line, String::new()),
            })
            .collect()
    }

    fn doc_methods(&self, class: &cst::Class) -> Vec<(String, Hint)> {
        let mut result = vec![];
        for (_, rest) in self.doc(class).into_iter().filter(|(tag, _)| tag == "@method") {
            let rest = rest.strip_prefix("static ").unwrap_or(&rest);
            if let Some((hint, rest)) = self.doc_type(rest, &[])
                && let Some(name) = rest.trim().split('(').next().filter(|name| !name.is_empty() && !name.contains(char::is_whitespace))
            {
                result.push((name.to_string(), hint));
            }
        }

        result
    }

    fn doc_type<'t>(&self, source: &'t str, templates: &[String]) -> Option<(Hint, &'t str)> {
        let mut depth = 0;
        let end = source
            .char_indices()
            .find(|(_, char)| {
                match char {
                    '<' | '(' | '{' => depth += 1,
                    '>' | ')' | '}' => depth -= 1,
                    _ => {}
                }
                depth == 0 && char.is_whitespace()
            })
            .map_or(source.len(), |(index, _)| index);
        let hint = self.doc_hint(&source[..end], templates)?;

        Some((hint, &source[end..]))
    }

    fn doc_hint(&self, source: &str, templates: &[String]) -> Option<Hint> {
        let mut members = vec![];
        let mut is_nullable = false;
        for member in split_top(source, '|') {
            let member = member.trim();
            let (member, nullable) = member.strip_prefix('?').map_or((member, false), |inner| (inner, true));
            is_nullable |= nullable;
            let hint = if let Some(inner) = member.strip_suffix("[]") {
                Hint::Generic("array".into(), vec![self.doc_hint(inner, templates)?])
            } else if let Some((name, arguments)) = member.strip_suffix('>').and_then(|member| member.split_once('<')) {
                let arguments = split_top(arguments, ',').into_iter().map(|argument| self.doc_hint(argument.trim(), templates)).collect::<Option<Vec<_>>>()?;
                Hint::Generic(self.doc_name(name, templates), arguments)
            } else if member.is_empty() || member.contains(['(', '{', '$', '\'']) && !member.starts_with('\\') {
                return None;
            } else {
                Hint::Name(self.doc_name(member, templates))
            };
            match hint {
                Hint::Name(name) if name == "null" => is_nullable = true,
                other => members.push(other),
            }
        }
        let joined = match members.len() {
            0 => return None,
            1 => members.remove(0),
            _ => Hint::Union(members),
        };

        Some(if is_nullable { Hint::Nullable(Box::new(joined)) } else { joined })
    }

    fn doc_name(&self, name: &str, templates: &[String]) -> String {
        const KEYWORDS: [&str; 20] = [
            "int",
            "string",
            "bool",
            "float",
            "array",
            "mixed",
            "null",
            "void",
            "object",
            "self",
            "static",
            "true",
            "false",
            "callable",
            "iterable",
            "list",
            "class-string",
            "non-empty-string",
            "non-empty-array",
            "positive-int",
        ];
        if KEYWORDS.contains(&name.to_ascii_lowercase().as_str()) {
            return name.to_ascii_lowercase();
        }
        if templates.iter().any(|template| template == name) {
            return name.to_string();
        }
        if let Some(name) = name.strip_prefix('\\') {
            return name.to_string();
        }
        let imports = self.imports.borrow();
        let (first, rest) = name.split_once('\\').map_or((name, None), |(first, rest)| (first, Some(rest)));
        match (imports.1.get(&first.to_ascii_lowercase()), rest) {
            (Some(imported), Some(rest)) => format!("{imported}\\{rest}"),
            (Some(imported), None) => imported.clone(),
            _ if imports.0.is_empty() => name.to_string(),
            _ => format!("{}\\{name}", imports.0),
        }
    }

    fn attributes(&self, lists: &cst::Sequence<cst::AttributeList>) -> Vec<Attribute> {
        lists
            .iter()
            .flat_map(|list| list.attributes.iter())
            .map(|attribute| Attribute {
                name: self.class_name(&attribute.name),
                arguments: attribute.argument_list.iter().flat_map(|list| list.arguments.iter()).filter_map(|argument| self.partial(argument)).collect(),
            })
            .collect()
    }

    fn partial(&self, argument: &cst::PartialArgument) -> Option<Argument> {
        match argument {
            cst::PartialArgument::Positional(argument) => Some(Argument { name: None, value: self.expression(argument.value) }),
            cst::PartialArgument::Named(argument) => Some(Argument { name: Some(text(argument.name.value)), value: self.expression(argument.value) }),
            _ => None,
        }
    }

    fn parameters(&self, list: &cst::FunctionLikeParameterList) -> Vec<Parameter> {
        list.parameters
            .iter()
            .map(|parameter| Parameter {
                at: self.at(parameter),
                name: variable(parameter.variable.name),
                hint: parameter.hint.as_ref().map(|hint| self.hint(hint)),
                default: parameter.default_value.as_ref().map(|default| self.expression(default.value)),
                variadic: parameter.ellipsis.is_some(),
                by_reference: parameter.ampersand.is_some(),
                promoted: !parameter.modifiers.is_empty(),
            })
            .collect()
    }

    fn hint(&self, hint: &cst::Hint) -> Hint {
        match hint {
            cst::Hint::Identifier(identifier) => Hint::Name(self.class_name(identifier)),
            cst::Hint::Parenthesized(inner) => self.hint(inner.hint),
            cst::Hint::Nullable(inner) => Hint::Nullable(Box::new(self.hint(inner.hint))),
            cst::Hint::Union(union) => {
                let mut members = vec![];
                let mut is_nullable = false;
                for member in [self.hint(union.left), self.hint(union.right)] {
                    match member {
                        Hint::Name(name) if name == "null" => is_nullable = true,
                        Hint::Nullable(inner) => {
                            is_nullable = true;
                            members.extend(flatten(*inner));
                        }
                        other => members.extend(flatten(other)),
                    }
                }
                let joined = if members.len() == 1 { members.remove(0) } else { Hint::Union(members) };
                if is_nullable { Hint::Nullable(Box::new(joined)) } else { joined }
            }
            cst::Hint::Array(_) => Hint::Name("array".into()),
            cst::Hint::Callable(_) => Hint::Name("callable".into()),
            cst::Hint::Null(_) => Hint::Name("null".into()),
            cst::Hint::Void(_) => Hint::Name("void".into()),
            cst::Hint::True(_) => Hint::Name("true".into()),
            cst::Hint::False(_) => Hint::Name("false".into()),
            cst::Hint::Bool(_) => Hint::Name("bool".into()),
            cst::Hint::Integer(_) => Hint::Name("int".into()),
            cst::Hint::Float(_) => Hint::Name("float".into()),
            cst::Hint::String(_) => Hint::Name("string".into()),
            cst::Hint::Static(_) => Hint::Name("static".into()),
            cst::Hint::Mixed(_) => Hint::Name("mixed".into()),
            cst::Hint::Self_(_) => Hint::Name("self".into()),
            _ => Hint::Other,
        }
    }

    fn statements(&self, statements: &[cst::Statement]) -> Vec<Statement> {
        statements.iter().map(|statement| self.statement(statement)).collect()
    }

    fn all<'b, 'c: 'b>(&self, items: impl Iterator<Item = &'b &'c cst::Expression<'c>>) -> Vec<Expr> {
        items.map(|item| self.expression(item)).collect()
    }

    fn statement(&self, statement: &cst::Statement) -> Statement {
        if let Some(offset) = self.invalid.iter().copied().find(|offset| contains(&statement.span(), *offset)) {
            return Statement { at: self.at_offset(offset), kind: Kind::Unsupported(NOT_UTF8) };
        }
        let kind = match statement {
            cst::Statement::Expression(statement) => Kind::Expression(self.expression(statement.expression)),
            cst::Statement::Return(statement) => Kind::Return(statement.value.map(|value| self.expression(value))),
            cst::Statement::Block(block) => Kind::Block(self.statements(block.statements.as_slice())),
            cst::Statement::If(statement) => self.condition(statement),
            cst::Statement::While(statement) => Kind::For {
                init: vec![],
                conditions: vec![self.expression(statement.condition)],
                advance: vec![],
                body: self.statements(statement.body.statements()),
            },
            cst::Statement::For(statement) => Kind::For {
                init: self.all(statement.initializations.iter()),
                conditions: self.all(statement.conditions.iter()),
                advance: self.all(statement.increments.iter()),
                body: self.statements(statement.body.statements()),
            },
            cst::Statement::Foreach(statement) => {
                let (key, value) = match &statement.target {
                    cst::ForeachTarget::Value(target) => (None, target.value),
                    cst::ForeachTarget::KeyValue(target) => (Some(self.expression(target.key)), target.value),
                };
                Kind::Foreach {
                    array: self.expression(statement.expression),
                    key,
                    value: self.expression(value),
                    body: self.statements(statement.body.statements()),
                }
            }
            cst::Statement::Break(statement) => Kind::Break(level(statement.level)),
            cst::Statement::Continue(statement) => Kind::Continue(level(statement.level)),
            cst::Statement::Try(statement) => Kind::Try {
                body: self.statements(statement.block.statements.as_slice()),
                catches: statement.catch_clauses.iter().map(|clause| self.catch(clause)).collect(),
                finally: statement.finally_clause.as_ref().map(|clause| Rc::new(self.statements(clause.block.statements.as_slice()))),
            },
            cst::Statement::Switch(statement) => {
                let cases = match &statement.body {
                    cst::SwitchBody::BraceDelimited(body) => &body.cases,
                    cst::SwitchBody::ColonDelimited(body) => &body.cases,
                };
                Kind::Switch { subject: self.expression(statement.expression), cases: cases.iter().map(|case| self.case(case)).collect() }
            }
            cst::Statement::Unset(statement) => Kind::Unset(self.all(statement.values.iter())),
            cst::Statement::Noop(_) => Kind::Nothing,
            cst::Statement::DoWhile(statement) => {
                Kind::DoWhile { body: self.statements(std::slice::from_ref(statement.statement)), condition: self.expression(statement.condition) }
            }
            cst::Statement::Static(_) => Kind::Unsupported("static variable"),
            cst::Statement::Global(_) => Kind::Unsupported("global variable"),
            cst::Statement::Echo(_) | cst::Statement::EchoTag(_) => Kind::Unsupported("echo"),
            _ => Kind::Unsupported("statement"),
        };

        Statement { at: self.at(statement), kind }
    }

    fn condition(&self, statement: &cst::If) -> Kind {
        let mut clauses = vec![(self.expression(statement.condition), self.statements(statement.body.statements()))];
        let otherwise = match &statement.body {
            cst::IfBody::Statement(body) => {
                for clause in body.else_if_clauses.iter() {
                    clauses.push((self.expression(clause.condition), self.statements(std::slice::from_ref(clause.statement))));
                }
                body.else_clause.as_ref().map(|clause| self.statements(std::slice::from_ref(clause.statement)))
            }
            cst::IfBody::ColonDelimited(body) => {
                for clause in body.else_if_clauses.iter() {
                    clauses.push((self.expression(clause.condition), self.statements(clause.statements.as_slice())));
                }
                body.else_clause.as_ref().map(|clause| self.statements(clause.statements.as_slice()))
            }
        };

        Kind::If { clauses, otherwise: otherwise.unwrap_or_default() }
    }

    fn catch(&self, clause: &cst::TryCatchClause) -> Catch {
        let mut classes = vec![];
        self.caught(&clause.hint, &mut classes);

        Catch {
            at: self.at(clause),
            classes,
            variable: clause.variable.as_ref().map(|item| variable(item.name)),
            body: self.statements(clause.block.statements.as_slice()),
        }
    }

    fn caught(&self, hint: &cst::Hint, classes: &mut Vec<String>) {
        match hint {
            cst::Hint::Identifier(identifier) => classes.push(self.class_name(identifier)),
            cst::Hint::Union(union) => {
                self.caught(union.left, classes);
                self.caught(union.right, classes);
            }
            _ => {}
        }
    }

    fn case(&self, case: &cst::SwitchCase) -> Case {
        match case {
            cst::SwitchCase::Expression(item) => {
                Case { at: self.at(item), condition: Some(self.expression(item.expression)), body: self.statements(item.statements.as_slice()) }
            }
            cst::SwitchCase::Default(item) => Case { at: self.at(item), condition: None, body: self.statements(item.statements.as_slice()) },
        }
    }

    fn boxed(&self, expression: &cst::Expression) -> Box<Expr> {
        Box::new(self.expression(expression))
    }

    fn expression(&self, expression: &cst::Expression) -> Expr {
        if let cst::Expression::Parenthesized(inner) = expression {
            return self.expression(inner.expression);
        }

        let at = self.at(expression);
        let Some(_nesting) = Nesting::enter() else {
            self.nested.borrow_mut().get_or_insert_with(|| at.clone());
            return Expr { at, node: Node::Null };
        };

        Expr { node: self.node(expression), at }
    }

    fn node(&self, expression: &cst::Expression) -> Node {
        match expression {
            cst::Expression::Literal(literal) => match literal {
                cst::Literal::String(string) => match string.value {
                    Some(value) => utf8_text(value).map_or(Node::Unsupported(NOT_UTF8), Node::String),
                    None => Node::Unsupported("string"),
                },
                cst::Literal::Integer(integer) => integer.value.and_then(|value| i64::try_from(value).ok()).map_or(Node::Unsupported("integer"), Node::Int),
                cst::Literal::Float(_) => Node::Unsupported("float"),
                cst::Literal::True(_) => Node::Bool(true),
                cst::Literal::False(_) => Node::Bool(false),
                cst::Literal::Null(_) => Node::Null,
            },
            cst::Expression::CompositeString(cst::CompositeString::Interpolated(string)) => self.interpolated(string.parts.iter()),
            cst::Expression::CompositeString(cst::CompositeString::Document(document)) if document.kind == cst::DocumentKind::Nowdoc => {
                nowdoc(document).map_or(Node::Unsupported(NOT_UTF8), Node::String)
            }
            cst::Expression::Binary(binary) => self.binary(binary),
            cst::Expression::UnaryPrefix(unary) => self.prefix(unary),
            cst::Expression::UnaryPostfix(unary) => Node::Increment {
                target: self.boxed(unary.operand),
                step: if matches!(unary.operator, cst::UnaryPostfixOperator::PostIncrement(_)) { 1 } else { -1 },
                prefix: false,
            },
            cst::Expression::Assignment(assignment) => self.assignment(assignment),
            cst::Expression::Conditional(conditional) => match conditional.then {
                Some(then) => Node::Ternary { condition: self.boxed(conditional.condition), then: self.boxed(then), otherwise: self.boxed(conditional.r#else) },
                None => Node::Unsupported("short ternary"),
            },
            cst::Expression::Array(array) => self.array(array.elements.iter()),
            cst::Expression::LegacyArray(array) => self.array(array.elements.iter()),
            cst::Expression::List(list) => self.array(list.elements.iter()),
            cst::Expression::ArrayAccess(access) => Node::Index { array: self.boxed(access.array), key: Some(self.boxed(access.index)) },
            cst::Expression::ArrayAppend(append) => Node::Index { array: self.boxed(append.array), key: None },
            cst::Expression::Closure(closure) => Node::Closure(Rc::new(Function {
                at: self.at(closure),
                shape: Shape::Closure,
                name: String::new(),
                attributes: vec![],
                parameters: self.parameters(&closure.parameter_list),
                uses: closure
                    .use_clause
                    .iter()
                    .flat_map(|clause| clause.variables.iter())
                    .map(|item| Use { name: variable(item.variable.name), by_reference: item.ampersand.is_some() })
                    .collect(),
                result: closure.return_type_hint.as_ref().map(|hint| self.hint(&hint.hint)),
                doc_result: None,
                templates: vec![],
                body: self.body(closure.body.statements.as_slice(), &self.parameters(&closure.parameter_list)),
                is_abstract: false,
                is_static: closure.r#static.is_some(),
                is_public: true,
                is_private: false,
            })),
            cst::Expression::ArrowFunction(function) => {
                let outer = self.unpacked.take();
                let value = self.expression(function.expression);
                *self.unpacked.borrow_mut() = outer;
                Node::Closure(Rc::new(Function {
                    at: self.at(function),
                    shape: Shape::Arrow,
                    name: String::new(),
                    attributes: vec![],
                    parameters: self.parameters(&function.parameter_list),
                    uses: vec![],
                    result: function.return_type_hint.as_ref().map(|hint| self.hint(&hint.hint)),
                    doc_result: None,
                    templates: vec![],
                    body: vec![Statement { at: value.at.clone(), kind: Kind::Return(Some(value)) }],
                    is_abstract: false,
                    is_static: function.r#static.is_some(),
                    is_public: true,
                    is_private: false,
                }))
            }
            cst::Expression::Variable(cst::Variable::Direct(item)) => Node::Variable(variable(item.name)),
            cst::Expression::ConstantAccess(access) => {
                let name = text(self.names.get(&access.name)).trim_start_matches('\\').to_string();
                let is_exact = self.names.is_imported(&access.name) || access.name.value().contains(&b'\\');
                let global = (!is_exact).then(|| text(access.name.last_segment()));
                match [Some(name), global].into_iter().flatten().find(|key| self.constants.contains_key(key)) {
                    Some(key) if self.expanding.borrow().contains(&key) => Node::Unsupported("constant that refers to itself"),
                    Some(key) => {
                        self.expanding.borrow_mut().push(key.clone());
                        let node = self.expression(self.constants[&key]).node;
                        self.expanding.borrow_mut().pop();
                        node
                    }
                    None => Node::Unsupported("constant"),
                }
            }
            cst::Expression::Match(item) => self.choice(item),
            cst::Expression::Yield(item) => match item {
                cst::Yield::Value(item) => Node::Yield(item.value.map(|value| self.boxed(value))),
                cst::Yield::Pair(_) => Node::Unsupported("yield with a key"),
                cst::Yield::From(item) => Node::YieldFrom(self.boxed(item.iterator)),
            },
            cst::Expression::Construct(construct) => match construct {
                cst::Construct::Isset(isset) => Node::Isset(self.all(isset.values.iter())),
                cst::Construct::Empty(empty) => Node::Empty(self.boxed(empty.value)),
                _ => Node::Unsupported("language construct"),
            },
            cst::Expression::Throw(throw) => Node::Throw(self.boxed(throw.exception)),
            cst::Expression::Call(call) => self.call(call),
            cst::Expression::PartialApplication(cst::PartialApplication::Method(item)) => match (&item.method, item.argument_list.arguments.as_slice()) {
                (cst::ClassLikeMemberSelector::Identifier(name), [cst::PartialArgument::VariadicPlaceholder(_)]) => {
                    Node::MethodReference { owner: self.boxed(item.object), name: text(name.value) }
                }
                _ => Node::Unsupported("partial application"),
            },
            cst::Expression::Access(access) => self.access(access),
            cst::Expression::Instantiation(item) => match self.class_reference(item.class) {
                Some(class) => Node::New { class, arguments: item.argument_list.as_ref().map(|list| self.arguments(list)).unwrap_or_default() },
                None => Node::Unsupported("dynamic class"),
            },
            cst::Expression::Clone(clone) => Node::Clone(self.boxed(clone.object)),
            _ => Node::Unsupported("expression"),
        }
    }

    fn interpolated<'b>(&self, parts: impl Iterator<Item = &'b cst::StringPart<'b>>) -> Node {
        parts
            .map(|part| match part {
                cst::StringPart::Literal(literal) => utf8_text(literal.value.unwrap_or(literal.raw)).map(Part::Text),
                cst::StringPart::Expression(expression) => Some(Part::Value(self.expression(expression))),
                cst::StringPart::BracedExpression(part) => Some(Part::Value(self.expression(part.expression))),
            })
            .collect::<Option<_>>()
            .map_or(Node::Unsupported(NOT_UTF8), Node::Interpolated)
    }

    fn array<'b>(&self, elements: impl Iterator<Item = &'b cst::ArrayElement<'b>>) -> Node {
        let mut items = vec![];
        let mut segments = vec![];
        for element in elements {
            items.push(match element {
                cst::ArrayElement::KeyValue(item) => Some(Item { key: Some(self.expression(item.key)), value: self.expression(item.value) }),
                cst::ArrayElement::Value(item) => Some(Item { key: None, value: self.expression(item.value) }),
                cst::ArrayElement::Variadic(item) => {
                    let literal = Node::Array(std::mem::take(&mut items));
                    segments.push(Argument { name: None, value: Expr { at: self.at(item), node: literal } });
                    segments.push(Argument { name: None, value: self.expression(item.value) });
                    continue;
                }
                cst::ArrayElement::Missing(_) => None,
            });
        }
        if segments.is_empty() {
            return Node::Array(items);
        }
        let is_text = |key: &Option<Expr>| match key {
            None => true,
            Some(Expr { node: Node::String(key), .. }) => key.parse::<i64>().is_err(),
            Some(_) => false,
        };
        let literal_items = segments.iter().filter_map(|argument| match &argument.value.node {
            Node::Array(items) => Some(items),
            _ => None,
        });
        if literal_items.chain([&items]).flatten().flatten().any(|item| !is_text(&item.key)) {
            return Node::Unsupported("key that is not a text in an array with unpacking");
        }
        segments.push(Argument { name: None, value: Expr { at: segments[0].value.at.clone(), node: Node::Array(items) } });

        Node::Function { name: "array_merge".into(), fallback: None, arguments: segments }
    }

    fn binary(&self, binary: &cst::Binary) -> Node {
        use cst::BinaryOperator as Source;
        let operator = match &binary.operator {
            Source::Addition(_) => Operator::Add,
            Source::Subtraction(_) => Operator::Subtract,
            Source::Multiplication(_) => Operator::Multiply,
            Source::StringConcat(_) => Operator::Concat,
            Source::NullCoalesce(_) => Operator::Coalesce,
            Source::Equal(_) => Operator::Equal,
            Source::NotEqual(_) | Source::AngledNotEqual(_) => Operator::NotEqual,
            Source::Identical(_) => Operator::Identical,
            Source::NotIdentical(_) => Operator::NotIdentical,
            Source::LessThan(_) => Operator::Less,
            Source::LessThanOrEqual(_) => Operator::LessOrEqual,
            Source::GreaterThan(_) => Operator::Greater,
            Source::GreaterThanOrEqual(_) => Operator::GreaterOrEqual,
            Source::And(_) | Source::LowAnd(_) => Operator::And,
            Source::Or(_) | Source::LowOr(_) => Operator::Or,
            Source::Instanceof(_) => {
                return match self.class_reference(binary.rhs) {
                    Some(class) => Node::InstanceOf(self.boxed(binary.lhs), class),
                    None => Node::Unsupported("dynamic instanceof"),
                };
            }
            _ => return Node::Unsupported("operator"),
        };

        Node::Binary(operator, self.boxed(binary.lhs), self.boxed(binary.rhs))
    }

    fn assignment(&self, assignment: &cst::Assignment) -> Node {
        use cst::AssignmentOperator as Source;
        let operator = match assignment.operator {
            Source::Assign(_) => return Node::Assign(self.boxed(assignment.lhs), self.boxed(assignment.rhs)),
            Source::Addition(_) => Operator::Add,
            Source::Subtraction(_) => Operator::Subtract,
            Source::Multiplication(_) => Operator::Multiply,
            Source::Concat(_) => Operator::Concat,
            Source::Coalesce(_) => Operator::Coalesce,
            _ => return Node::Unsupported("assignment operator"),
        };

        Node::Compound(operator, self.boxed(assignment.lhs), self.boxed(assignment.rhs))
    }

    fn prefix(&self, unary: &cst::UnaryPrefix) -> Node {
        use cst::UnaryPrefixOperator as Source;
        match unary.operator {
            Source::Not(_) => Node::Not(self.boxed(unary.operand)),
            Source::Negation(_) => Node::Negate(self.boxed(unary.operand)),
            Source::BoolCast(..) | Source::BooleanCast(..) => Node::Cast(Cast::Bool, self.boxed(unary.operand)),
            Source::IntCast(..) | Source::IntegerCast(..) => Node::Cast(Cast::Int, self.boxed(unary.operand)),
            Source::StringCast(..) => Node::Cast(Cast::String, self.boxed(unary.operand)),
            Source::PreIncrement(_) => Node::Increment { target: self.boxed(unary.operand), step: 1, prefix: true },
            Source::PreDecrement(_) => Node::Increment { target: self.boxed(unary.operand), step: -1, prefix: true },
            Source::Reference(_) => Node::Unsupported("reference"),
            _ => Node::Unsupported("operator"),
        }
    }

    fn choice(&self, item: &cst::Match) -> Node {
        let mut arms = vec![];
        let mut default = None;
        for arm in item.arms.iter() {
            match arm {
                cst::MatchArm::Expression(arm) => arms.push(Arm { conditions: self.all(arm.conditions.iter()), body: self.expression(arm.expression) }),
                cst::MatchArm::Default(arm) => default = Some(self.boxed(arm.expression)),
            }
        }

        Node::Match { subject: self.boxed(item.expression), arms, default }
    }

    fn class_reference(&self, expression: &cst::Expression) -> Option<String> {
        match expression {
            cst::Expression::Identifier(identifier) => Some(self.class_name(identifier)),
            cst::Expression::ConstantAccess(access) => Some(self.class_name(&access.name)),
            cst::Expression::Self_(_) => Some("self".into()),
            cst::Expression::Static(_) => Some("static".into()),
            cst::Expression::Parent(_) => Some("parent".into()),
            _ => None,
        }
    }

    fn arguments(&self, list: &cst::ArgumentList) -> Vec<Argument> {
        let (mut named, mut unpacked) = (false, false);
        let mut result = vec![];
        for argument in list.arguments.iter() {
            let misordered = match argument {
                cst::Argument::Positional(item) if named && item.ellipsis.is_some() => Some("Cannot use argument unpacking after named arguments"),
                cst::Argument::Positional(_) if named => Some("Cannot use positional argument after named argument"),
                cst::Argument::Positional(item) if unpacked && item.ellipsis.is_none() => Some("Cannot use positional argument after argument unpacking"),
                _ => None,
            };
            if let Some(message) = misordered {
                self.misordered.borrow_mut().get_or_insert_with(|| (self.at(argument), message));
            }
            match argument {
                cst::Argument::Positional(item) if item.ellipsis.is_some() => {
                    unpacked = true;
                    result.extend(self.unpacked(item));
                }
                cst::Argument::Positional(item) => result.push(Argument { name: None, value: self.expression(item.value) }),
                cst::Argument::Named(item) => {
                    named = true;
                    result.push(Argument { name: Some(text(item.name.value)), value: self.expression(item.value) });
                }
            }
        }

        result
    }

    fn unpacked(&self, item: &cst::PositionalArgument) -> Vec<Argument> {
        let at = self.at(item);
        let value = self.expression(item.value);
        match value.node {
            Node::Array(items) if let Some(arguments) = spread(&items) => arguments,
            Node::Variable(name) if let Some(&count) = self.unpacked.borrow().get(&name) => (0..count)
                .map(|index| {
                    let array = Box::new(Expr { at: at.clone(), node: Node::Variable(name.clone()) });
                    let key = Some(Box::new(Expr { at: at.clone(), node: Node::Int(index as i64) }));
                    Argument { name: None, value: Expr { at: at.clone(), node: Node::Index { array, key } } }
                })
                .collect(),
            _ => vec![Argument { name: None, value: Expr { at, node: Node::Unpack(Box::new(value)) } }],
        }
    }

    fn body(&self, statements: &[cst::Statement], parameters: &[Parameter]) -> Vec<Statement> {
        let outer = self.unpacked.take();
        let mut body = self.statements(statements);
        let lists = unpacked_lists(&body, parameters);
        if !lists.is_empty() {
            *self.unpacked.borrow_mut() = lists;
            body = self.statements(statements);
        }
        *self.unpacked.borrow_mut() = outer;

        body
    }

    fn call(&self, call: &cst::Call) -> Node {
        match call {
            cst::Call::Function(call) => {
                let arguments = self.arguments(&call.argument_list);
                match call.function {
                    cst::Expression::Identifier(identifier) => {
                        let name = text(self.names.get(identifier)).trim_start_matches('\\').to_string();
                        let short = text(identifier.last_segment());
                        let is_exact = self.names.is_imported(identifier) || identifier.value().contains(&b'\\');
                        Node::Function { fallback: (!is_exact && name != short).then(|| short.into()), name, arguments }
                    }
                    callee => Node::Invoke { callee: self.boxed(callee), arguments },
                }
            }
            cst::Call::Method(call) => match &call.method {
                cst::ClassLikeMemberSelector::Identifier(name) => {
                    Node::Method { owner: self.boxed(call.object), name: text(name.value), arguments: self.arguments(&call.argument_list) }
                }
                _ => Node::Unsupported("dynamic method"),
            },
            cst::Call::NullSafeMethod(call) => match &call.method {
                cst::ClassLikeMemberSelector::Identifier(name) => {
                    let owner = self.expression(call.object);
                    if !is_plain_place(&owner.node) {
                        return Node::Unsupported("nullsafe call on a value that is not a variable or a property");
                    }
                    let at = owner.at.clone();
                    let condition = Expr {
                        at: at.clone(),
                        node: Node::Binary(Operator::Identical, Box::new(owner.clone()), Box::new(Expr { at: at.clone(), node: Node::Null })),
                    };
                    let method = Node::Method { owner: Box::new(owner), name: text(name.value), arguments: self.arguments(&call.argument_list) };
                    Node::Ternary {
                        condition: Box::new(condition),
                        then: Box::new(Expr { at: at.clone(), node: Node::Null }),
                        otherwise: Box::new(Expr { at, node: method }),
                    }
                }
                _ => Node::Unsupported("dynamic method"),
            },
            cst::Call::StaticMethod(call) => match (self.class_reference(call.class), &call.method) {
                (Some(class), cst::ClassLikeMemberSelector::Identifier(name)) => {
                    Node::StaticMethod { class, name: text(name.value), arguments: self.arguments(&call.argument_list) }
                }
                _ => Node::Unsupported("dynamic call"),
            },
        }
    }

    fn access(&self, access: &cst::Access) -> Node {
        let property = |owner, name: &cst::ClassLikeMemberSelector, nullsafe| match name {
            cst::ClassLikeMemberSelector::Identifier(name) => Node::Property { owner: self.boxed(owner), name: text(name.value), nullsafe },
            _ => Node::Unsupported("dynamic property"),
        };
        match access {
            cst::Access::Property(access) => property(access.object, &access.property, false),
            cst::Access::NullSafeProperty(access) => property(access.object, &access.property, true),
            cst::Access::StaticProperty(access) => match (self.class_reference(access.class), &access.property) {
                (Some(class), cst::Variable::Direct(property)) => Node::StaticProperty { class, name: variable(property.name) },
                _ => Node::Unsupported("static property"),
            },
            cst::Access::ClassConstant(access) => match (self.class_reference(access.class), &access.constant) {
                (Some(class), cst::ClassLikeConstantSelector::Identifier(name)) => Node::ClassConstant { class, name: text(name.value) },
                (None, cst::ClassLikeConstantSelector::Identifier(name)) if name.value == b"class" => Node::ClassOf(self.boxed(access.class)),
                _ => Node::Unsupported("dynamic constant"),
            },
        }
    }
}

fn is_private(modifiers: &cst::Sequence<Modifier>) -> bool {
    modifiers.iter().any(|modifier| matches!(modifier, Modifier::Private(_)))
}

fn is_readonly(modifiers: &cst::Sequence<Modifier>) -> bool {
    modifiers.iter().any(|modifier| matches!(modifier, Modifier::Readonly(_)))
}

fn is_public(modifiers: &cst::Sequence<Modifier>) -> bool {
    !modifiers.iter().any(|modifier| matches!(modifier, Modifier::Private(_) | Modifier::Protected(_)))
}

fn nowdoc(document: &cst::DocumentString) -> Option<String> {
    document
        .parts
        .iter()
        .map(|part| match part {
            cst::StringPart::Literal(literal) => utf8_text(literal.raw),
            _ => Some(String::new()),
        })
        .collect()
}

fn level(expression: Option<&cst::Expression>) -> usize {
    match expression {
        Some(cst::Expression::Literal(cst::Literal::Integer(integer))) => integer.value.unwrap_or(1) as usize,
        _ => 1,
    }
}

fn flatten(hint: Hint) -> Vec<Hint> {
    match hint {
        Hint::Union(members) => members,
        other => vec![other],
    }
}

fn split_top(source: &str, separator: char) -> Vec<&str> {
    let mut parts = vec![];
    let (mut depth, mut start) = (0, 0);
    for (index, char) in source.char_indices() {
        match char {
            '<' | '(' | '{' => depth += 1,
            '>' | ')' | '}' => depth -= 1,
            _ if char == separator && depth == 0 => {
                parts.push(&source[start..index]);
                start = index + 1;
            }
            _ => {}
        }
    }
    parts.push(&source[start..]);

    parts
}

fn unpacked_lists(body: &[Statement], parameters: &[Parameter]) -> HashMap<String, usize> {
    let mut lists = HashMap::new();
    for (index, statement) in body.iter().enumerate() {
        let Kind::Expression(Expr { node: Node::Assign(target, value), .. }) = &statement.kind else { continue };
        let (Node::Variable(name), Node::Array(items)) = (&target.node, &value.node) else { continue };
        if parameters.iter().any(|parameter| &parameter.name == name) || items.iter().any(|item| item.as_ref().is_none_or(|item| item.key.is_some())) {
            continue;
        }
        let (before, after) = (uses(&body[..index], name), uses(&body[index..], name));
        if before == (0, 0, false) && after.1 > 0 && after.0 == after.1 + 1 && !after.2 {
            lists.insert(name.clone(), items.len());
        }
    }

    lists
}

fn uses(body: &[Statement], name: &str) -> (usize, usize, bool) {
    let (mut mentions, mut unpacks, mut changed) = (0, 0, false);
    let is_name = |expression: &Expr| matches!(&expression.node, Node::Variable(other) if other == name);
    for statement in body {
        statement.walk(&mut |statement| {
            match &statement.kind {
                Kind::Foreach { key, value, .. } => {
                    changed |= key.iter().chain([value]).any(|target| target.any(&mut |node| matches!(node, Node::Variable(other) if other == name)))
                }
                Kind::Try { catches, .. } => changed |= catches.iter().any(|catch| catch.variable.as_deref() == Some(name)),
                Kind::Unsupported(_) => changed = true,
                _ => {}
            }
            for expression in statement.expressions() {
                expression.walk(&mut |expression| match &expression.node {
                    Node::Variable(other) if other == name => mentions += 1,
                    Node::Unpack(value) if is_name(value) => unpacks += 1,
                    Node::Closure(closure) => changed |= closure.uses.iter().any(|item| item.name == name),
                    _ => {}
                });
            }
        });
    }

    (mentions, unpacks, changed)
}

fn is_plain_place(node: &Node) -> bool {
    match node {
        Node::Variable(_) => true,
        Node::Property { owner, .. } => is_plain_place(&owner.node),
        _ => false,
    }
}
