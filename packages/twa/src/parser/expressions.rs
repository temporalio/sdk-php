use super::constants::predefined;
use super::source::{text, utf8_text, variable};
use super::strings::{has_escaped_quote, nowdoc};
use super::{Lowering, NOT_UTF8};
use crate::ast::{Cast, Expr, Function, Kind, Node, Shape, Statement, Use};
use crate::error::Nesting;
use mago_syntax::cst::{self};
use std::rc::Rc;

impl Lowering<'_> {
    pub(super) fn expression(&self, expression: &cst::Expression) -> Expr {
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

    pub(super) fn boxed(&self, expression: &cst::Expression) -> Box<Expr> {
        Box::new(self.expression(expression))
    }

    pub(super) fn all<'b, 'c: 'b>(&self, items: impl Iterator<Item = &'b &'c cst::Expression<'c>>) -> Vec<Expr> {
        items.map(|item| self.expression(item)).collect()
    }

    pub(super) fn node(&self, expression: &cst::Expression) -> Node {
        match expression {
            cst::Expression::Literal(literal) => match literal {
                cst::Literal::String(string) => match string.value {
                    Some(value) => utf8_text(value).map_or(Node::Unsupported(NOT_UTF8), Node::String),
                    None => Node::Unsupported("string"),
                },
                cst::Literal::Integer(integer) => integer.value.and_then(|value| i64::try_from(value).ok()).map_or(Node::Unsupported("integer"), Node::Int),
                cst::Literal::Float(float) => Node::Float(text(float.raw)),
                cst::Literal::True(_) => Node::Bool(true),
                cst::Literal::False(_) => Node::Bool(false),
                cst::Literal::Null(_) => Node::Null,
            },
            cst::Expression::CompositeString(cst::CompositeString::Interpolated(string)) => self.interpolated(string.parts.iter()),
            cst::Expression::CompositeString(cst::CompositeString::Document(document)) if document.kind == cst::DocumentKind::Nowdoc => {
                nowdoc(document).map_or(Node::Unsupported(NOT_UTF8), Node::String)
            }
            cst::Expression::CompositeString(cst::CompositeString::Document(document)) => match has_escaped_quote(document) {
                true => Node::Unsupported("escaped double quote in a heredoc"),
                false => self.interpolated(document.parts.iter()),
            },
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
                None => {
                    let (condition, then) = self.kept(conditional.condition);
                    Node::Ternary { condition: Box::new(condition), then: Box::new(then), otherwise: self.boxed(conditional.r#else) }
                }
            },
            cst::Expression::Array(array) => self.array(array.elements.iter()),
            cst::Expression::LegacyArray(array) => self.array(array.elements.iter()),
            cst::Expression::List(list) => self.array(list.elements.iter()),
            cst::Expression::ArrayAccess(access) => {
                let key = match access.index {
                    cst::Expression::Identifier(name) => Box::new(Expr { at: self.at(access.index), node: Node::String(text(name.value())) }),
                    index => self.boxed(index),
                };
                Node::Index { array: self.boxed(access.array), key: Some(key) }
            }
            cst::Expression::ArrayAppend(append) => Node::Index { array: self.boxed(append.array), key: None },
            cst::Expression::Closure(closure) => Node::Closure(Rc::new(Function {
                at: self.at(closure),
                shape: Shape::Closure,
                name: String::new(),
                scope: String::new(),
                attributes: vec![],
                parameters: self.parameters(&closure.parameter_list),
                uses: closure
                    .use_clause
                    .iter()
                    .flat_map(|clause| clause.variables.iter())
                    .map(|item| Use { name: variable(item.variable.name), by_reference: item.ampersand.is_some() })
                    .filter(|item| !self.statics.borrow().contains(&item.name))
                    .collect(),
                result: closure.return_type_hint.as_ref().map(|hint| self.hint(&hint.hint)),
                doc_result: None,
                templates: vec![],
                reference: None,
                body: self.closure_body(closure),
                is_abstract: false,
                is_static: closure.r#static.is_some(),
                is_public: true,
                is_private: false,
                pairs: None,
            })),
            cst::Expression::ArrowFunction(function) => {
                let outer = self.unpacked.take();
                let outer_statics = self.statics.borrow().clone();
                let parameters = self.parameters(&function.parameter_list);
                self.statics.borrow_mut().retain(|name| parameters.iter().all(|parameter| &parameter.name != name));
                let value = self.expression(function.expression);
                *self.unpacked.borrow_mut() = outer;
                *self.statics.borrow_mut() = outer_statics;
                Node::Closure(Rc::new(Function {
                    at: self.at(function),
                    shape: Shape::Arrow,
                    name: String::new(),
                    scope: String::new(),
                    attributes: vec![],
                    parameters: self.parameters(&function.parameter_list),
                    uses: vec![],
                    result: function.return_type_hint.as_ref().map(|hint| self.hint(&hint.hint)),
                    doc_result: None,
                    templates: vec![],
                    reference: None,
                    body: vec![Statement { at: value.at.clone(), kind: Kind::Return(Some(value)) }],
                    is_abstract: false,
                    is_static: function.r#static.is_some(),
                    is_public: true,
                    is_private: false,
                    pairs: None,
                }))
            }
            cst::Expression::Identifier(identifier) => Node::String(text(identifier.value())),
            cst::Expression::Variable(cst::Variable::Direct(item)) => match variable(item.name) {
                name if self.statics.borrow().contains(&name) => Node::StaticVariable(name),
                name => self.elements.borrow().get(&name).cloned().unwrap_or(Node::Variable(name)),
            },
            cst::Expression::ConstantAccess(access) => {
                let name = text(self.names.get(&access.name)).trim_start_matches('\\').to_string();
                let is_exact = self.names.is_imported(&access.name) || access.name.value().contains(&b'\\');
                let global = (!is_exact).then(|| text(access.name.last_segment()));
                let predefined = predefined(&text(access.name.last_segment())).filter(|_| global.is_some() || !name.contains('\\'));
                match [Some(name), global].into_iter().flatten().find(|key| self.constants.contains_key(key)) {
                    Some(key) if self.expanding.borrow().contains(&key) => Node::Unsupported("constant that refers to itself"),
                    Some(key) => {
                        self.expanding.borrow_mut().push(key.clone());
                        let node = self.expression(self.constants[&key]).node;
                        self.expanding.borrow_mut().pop();
                        node
                    }
                    None => predefined.unwrap_or(Node::Unsupported("constant")),
                }
            }
            cst::Expression::Match(item) => self.choice(item),
            cst::Expression::Yield(item) => match item {
                cst::Yield::Value(item) => Node::Yield(item.value.map(|value| self.boxed(value))),
                cst::Yield::Pair(pair) => match self.expression(pair.key) {
                    key @ Expr { node: Node::Int(_) | Node::String(_) | Node::Variable(_), .. } => {
                        self.yielded_keys.borrow_mut().insert(self.at(item).span.start, key);
                        Node::Yield(Some(self.boxed(pair.value)))
                    }
                    _ => Node::Unsupported("yield with a computed key"),
                },
                cst::Yield::From(item) => crate::prelude::delegated(self.expression(item.iterator)),
            },
            cst::Expression::Construct(construct) => match construct {
                cst::Construct::Isset(isset) => Node::Isset(self.all(isset.values.iter())),
                cst::Construct::Empty(empty) => Node::Empty(self.boxed(empty.value)),
                cst::Construct::Print(print) => Node::Match {
                    subject: Box::new(Expr { at: self.at(print.value), node: Node::Cast(Cast::String, self.boxed(print.value)) }),
                    arms: vec![],
                    default: Some(Box::new(Expr { at: self.at(print.value), node: Node::Int(1) })),
                },
                cst::Construct::Exit(_) | cst::Construct::Die(_) => Node::Exit,
                _ => Node::Unsupported("language construct"),
            },
            cst::Expression::Throw(throw) => Node::Throw(self.boxed(throw.exception)),
            cst::Expression::Call(call) => self.call(call),
            cst::Expression::PartialApplication(cst::PartialApplication::Function(item)) if item.argument_list.is_first_class_callable() => {
                match item.function {
                    cst::Expression::Identifier(identifier) => {
                        crate::prelude::reference(&self.at(item), Expr { at: self.at(item), node: Node::String(text(identifier.last_segment())) })
                    }
                    _ => Node::Unsupported("partial application"),
                }
            }
            cst::Expression::PartialApplication(cst::PartialApplication::StaticMethod(item)) if item.argument_list.is_first_class_callable() => {
                match (self.class_reference(item.class), &item.method) {
                    (Some(class), cst::ClassLikeMemberSelector::Identifier(name)) => {
                        crate::prelude::reference(&self.at(item), crate::prelude::static_callable(&self.at(item), class, text(name.value)))
                    }
                    _ => Node::Unsupported("partial application"),
                }
            }
            cst::Expression::PartialApplication(cst::PartialApplication::Method(item)) => match (&item.method, item.argument_list.arguments.as_slice()) {
                (cst::ClassLikeMemberSelector::Identifier(name), [cst::PartialArgument::VariadicPlaceholder(_)]) => {
                    Node::MethodReference { owner: self.boxed(item.object), name: text(name.value) }
                }
                _ => Node::Unsupported("partial application"),
            },
            cst::Expression::Access(access) => self.access(access),
            cst::Expression::Instantiation(item) => match self.class_reference(item.class) {
                Some(class) => {
                    Node::New { class, arguments: item.argument_list.as_ref().map(|list| self.arguments(&mut list.arguments.iter())).unwrap_or_default() }
                }
                None => {
                    let arguments = item.argument_list.as_ref().map(|list| self.arguments(&mut list.arguments.iter())).unwrap_or_default();
                    let class = self.expression(item.class);
                    self.dynamic(&class, |name| Some(Node::New { class: crate::prelude::class_name(name)?, arguments: arguments.clone() }))
                        .unwrap_or(Node::Unsupported("dynamic class"))
                }
            },
            cst::Expression::AnonymousClass(item) => self.anonymous(item),
            cst::Expression::Clone(clone) => Node::Clone(self.boxed(clone.object)),
            _ => Node::Unsupported("expression"),
        }
    }
}
