use super::WORKFLOW;
use super::arguments::assigned;
use super::body::{Found, Hit, MethodName, Parsed, Place, Receiver};
use crate::ast::{At, Expr, Node, Operator};
use crate::error::{Error, Result};
use crate::project::{Project, ProjectIndex};
use mago_allocator::LocalArena;
use mago_database::file::File;
use mago_names::ResolvedNames;
use mago_names::resolver::NameResolver;
use mago_span::HasSpan;
use mago_syntax::cst;
use mago_syntax::parser::parse_file;
use mago_syntax::walker::Walker;
use std::path::Path;
use std::sync::Arc;

#[derive(Clone, Copy)]
pub(super) struct Scan<'a> {
    pub(super) index: &'a Arc<ProjectIndex>,
    pub(super) file: &'a File,
    pub(super) names: &'a ResolvedNames<'a>,
    pub(super) path: &'a str,
    pub(super) owner: Option<&'a str>,
    pub(super) parameters: Option<&'a cst::FunctionLikeParameterList<'a>>,
    pub(super) is_callback: bool,
}

pub(super) fn parse(index: &Arc<ProjectIndex>, path: &Path, shown: &str) -> Result<Parsed> {
    let content = std::fs::read(path).map_err(|error| Error::Project(format!("Unable to read {}: {error}.", path.display())))?;

    parse_text(index, content, shown)
}

pub(super) fn parse_text(index: &Arc<ProjectIndex>, content: Vec<u8>, shown: &str) -> Result<Parsed> {
    let arena = LocalArena::new();
    let file = File::ephemeral(shown.as_bytes().to_vec().into(), content.into());
    let program = parse_file(&arena, &file);
    crate::parser::readable(program, &file, shown)?;
    let names = NameResolver::new(&arena).resolve(program);
    let mut parsed = Parsed::default();
    Walker::<Parsed>::walk_program(
        &Scan { index, file: &file, names: &names, path: shown, owner: None, parameters: None, is_callback: false },
        program,
        &mut parsed,
    );

    Ok(parsed)
}

pub(super) fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).trim_start_matches('\\').to_string()
}

pub(super) fn evaluate(project: &Project, expr: &Expr, owner: &str, depth: usize) -> Option<serde_json::Value> {
    if depth > 32 {
        return None;
    }
    match &expr.node {
        Node::Binary(Operator::Concat, left, right) => {
            Some((evaluate(project, left, owner, depth + 1)?.as_str()?.to_owned() + evaluate(project, right, owner, depth + 1)?.as_str()?).into())
        }
        Node::ClassConstant { class, name } if name != "class" => {
            let class = if class == "self" || class == "static" { owner } else { class };
            for unit in project.lineage(class).ok()? {
                if let Some(item) = unit.constants.iter().find(|item| item.name == *name) {
                    return evaluate(project, item.value.as_ref()?, &unit.name, depth + 1);
                }
            }
            None
        }
        _ => project.evaluate(expr, owner).ok(),
    }
}
impl<'a> Scan<'a> {
    pub(super) fn string(&self, value: &cst::Expression) -> Option<String> {
        match value.unparenthesized() {
            cst::Expression::Literal(cst::Literal::String(s)) => Some(String::from_utf8_lossy(s.value?).into_owned()),
            cst::Expression::Binary(binary) if binary.operator.is_concatenation() => Some(self.string(binary.lhs)? + &self.string(binary.rhs)?),
            value => self.constant(value)?.as_str().map(str::to_owned),
        }
    }

    pub(super) fn constant(&self, value: &cst::Expression) -> Option<serde_json::Value> {
        if let cst::Expression::Access(cst::Access::Property(access)) = value
            && matches!(&access.property,cst::ClassLikeMemberSelector::Identifier(name) if name.value==b"value")
            && self.case_name(access.object).is_some()
        {
            return self.constant(access.object.unparenthesized());
        }
        if let cst::Expression::ArrayAccess(access) = value {
            let array = self.constant(access.array.unparenthesized())?;
            let key = self.scalar(access.index)?;
            return match key {
                serde_json::Value::String(name) => array.get(&name).cloned(),
                serde_json::Value::Number(number) => array.get(usize::try_from(number.as_u64()?).ok()?).or_else(|| array.get(number.to_string())).cloned(),
                _ => None,
            };
        }
        let cst::Expression::Access(cst::Access::ClassConstant(access)) = value else { return None };
        let cst::ClassLikeConstantSelector::Identifier(name) = &access.constant else { return None };
        let (_, class) = self.class_receiver(access.class)?;
        if name.value == b"class" {
            return Some(class.into());
        }
        let at = At { file: self.path.into(), line: self.line(access), span: 0..0 };
        let node = Node::ClassConstant { class, name: text(name.value) };
        evaluate(&Project::from_index(Arc::clone(self.index)), &Expr { at, node }, self.owner.unwrap_or_default(), 0)
    }

    pub(super) fn scalar(&self, value: &cst::Expression) -> Option<serde_json::Value> {
        match value.unparenthesized() {
            cst::Expression::Binary(binary) if !binary.operator.is_concatenation() => {
                let left = self.scalar(binary.lhs)?.as_i64()?;
                let right = self.scalar(binary.rhs)?.as_i64()?;
                match binary.operator {
                    cst::BinaryOperator::Addition(_) => left.checked_add(right),
                    cst::BinaryOperator::Subtraction(_) => left.checked_sub(right),
                    cst::BinaryOperator::Multiplication(_) => left.checked_mul(right),
                    cst::BinaryOperator::Modulo(_) => left.checked_rem(right),
                    _ => None,
                }
                .map(Into::into)
            }
            cst::Expression::Literal(cst::Literal::Integer(item)) => Some(item.value?.into()),
            cst::Expression::Literal(cst::Literal::Float(item)) => Some(item.value.0.into()),
            cst::Expression::UnaryPrefix(item) if matches!(item.operator, cst::UnaryPrefixOperator::Negation(_)) => {
                Some(self.scalar(item.operand)?.as_i64()?.checked_neg()?.into())
            }
            cst::Expression::Literal(cst::Literal::True(_)) => Some(true.into()),
            cst::Expression::Literal(cst::Literal::False(_)) => Some(false.into()),
            cst::Expression::Literal(cst::Literal::Null(_)) => Some(serde_json::Value::Null),
            cst::Expression::Access(cst::Access::ClassConstant(_)) => self.constant(value.unparenthesized()),
            value => self.string(value).map(Into::into),
        }
    }

    pub(super) fn line(&self, node: &impl HasSpan) -> u32 {
        self.file.line_number(node.span().start.offset) + 1
    }

    pub(super) fn place(&self, node: &impl HasSpan) -> Place {
        let span = node.span();
        Place { line: self.line(node), column: self.file.column_number(span.start.offset) + 1, start: span.start.offset, end: span.end.offset }
    }

    pub(super) fn source(&self, node: &impl HasSpan) -> String {
        let span = node.span();
        String::from_utf8_lossy(&self.file.contents[span.start.offset as usize..span.end.offset as usize]).into_owned()
    }

    pub(super) fn class_name(&self, identifier: &cst::Identifier) -> String {
        text(self.names.resolve(identifier).unwrap_or_else(|| identifier.value()))
    }

    pub(super) fn attributes(&self, lists: &cst::Sequence<cst::AttributeList>) -> Vec<String> {
        lists.iter().flat_map(|list| list.attributes.iter()).map(|attribute| self.class_name(&attribute.name)).collect()
    }

    pub(super) fn hint(&self, hint: &cst::Hint) -> Option<String> {
        match hint {
            cst::Hint::Identifier(identifier) => Some(self.class_name(identifier)),
            cst::Hint::Nullable(inner) => self.hint(inner.hint),
            _ => None,
        }
    }

    pub(super) fn case_name(&self, value: &cst::Expression) -> Option<String> {
        let cst::Expression::Access(cst::Access::ClassConstant(access)) = value.unparenthesized() else { return None };
        let cst::ClassLikeConstantSelector::Identifier(name) = &access.constant else { return None };
        let (_, class) = self.class_receiver(access.class)?;
        let name = text(name.value);
        let unit = Project::from_index(Arc::clone(self.index)).find(&class).ok()??;
        unit.constants.iter().any(|item| item.is_case && item.name == name).then(|| format!("{class}::{name}"))
    }

    pub(super) fn receiver(&self, object: &cst::Expression, found: &Found) -> Option<Receiver> {
        match assigned(object, found) {
            cst::Expression::Access(cst::Access::ClassConstant(access)) => return Some(self.class_receiver(access.class)?.0),
            cst::Expression::Instantiation(item) => return Some(self.constructed(item.class, found)?.0),
            _ => {}
        }
        match object {
            cst::Expression::Parenthesized(inner) => self.receiver(inner.expression, found),
            cst::Expression::Variable(cst::Variable::Direct(variable)) if self.owner.is_some() && variable.name == b"$this" => Some(Receiver::This),
            cst::Expression::Variable(cst::Variable::Direct(variable)) => {
                let parameter = self.parameters?.parameters.iter().find(|parameter| parameter.variable.name == variable.name)?;
                self.hint(parameter.hint.as_ref()?).map(Receiver::Class)
            }
            cst::Expression::Access(cst::Access::Property(access)) => match (self.receiver(access.object, found)?, &access.property) {
                (Receiver::This, cst::ClassLikeMemberSelector::Identifier(name)) => Some(Receiver::Property(String::from_utf8_lossy(name.value).into_owned())),
                _ => None,
            },
            _ => None,
        }
    }

    pub(super) fn constructed(&self, class: &cst::Expression, found: &Found) -> Option<(Receiver, String)> {
        self.class_receiver(class).or_else(|| {
            let name = self.string(assigned(class, found))?;
            let name = name.trim_start_matches('\\').to_owned();
            Some((Receiver::Class(name.clone()), name))
        })
    }

    pub(super) fn class_receiver(&self, class: &cst::Expression) -> Option<(Receiver, String)> {
        match class {
            cst::Expression::Identifier(identifier) => {
                let name = self.class_name(identifier);
                Some((Receiver::Class(name.clone()), name))
            }
            cst::Expression::Self_(_) => Some((Receiver::Self_, self.owner?.to_string())),
            cst::Expression::Static(_) => Some((Receiver::Static, self.owner?.to_string())),
            cst::Expression::Parent(_) if self.owner.is_some() => Some((Receiver::Parent, "parent".into())),
            _ => None,
        }
    }

    pub(super) fn method_name(&self, method: &cst::ClassLikeMemberSelector, found: &Found) -> MethodName {
        let value = match method {
            cst::ClassLikeMemberSelector::Identifier(name) => return MethodName::Known(text(name.value)),
            cst::ClassLikeMemberSelector::Variable(cst::Variable::Direct(var)) => found.values.get(&text(var.name)).copied(),
            cst::ClassLikeMemberSelector::Expression(item) => Some(assigned(item.expression, found)),
            _ => None,
        };
        if let Some(cst::Expression::Access(cst::Access::ClassConstant(access))) = value
            && matches!(access.class, cst::Expression::Static(_))
            && let cst::ClassLikeConstantSelector::Identifier(name) = &access.constant
        {
            let at = At { file: self.path.into(), line: self.line(access), span: 0..0 };
            let node = Node::ClassConstant { class: "static".into(), name: text(name.value) };
            return MethodName::Late(Expr { at, node });
        }
        MethodName::Known(value.and_then(|value| self.string(value)).unwrap_or_else(|| "*".into()))
    }

    pub(super) fn workflow_method(&self, call: &cst::StaticMethodCall, found: &Found) -> Option<String> {
        self.class_receiver(call.class).filter(|(_, class)| class.eq_ignore_ascii_case(WORKFLOW))?;
        match self.method_name(&call.method, found) {
            MethodName::Known(name) => Some(name.to_ascii_lowercase()),
            MethodName::Late(_) => None,
        }
    }

    pub(super) fn hit(&self, node: &impl HasSpan, construct: String, reason: &'static str, found: &mut Found) {
        found.hits.push(Hit { construct, reason, place: self.place(node) });
    }
}
