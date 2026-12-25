use super::super::Builder;
use crate::declaration::Type;
use mago_syntax::cst::{Hint, Identifier};
use twa_ir::graph::Line;

const PLAIN: [Type; 13] = [
    Type::Null,
    Type::True,
    Type::False,
    Type::Int,
    Type::Float,
    Type::Text,
    Type::Array,
    Type::Callable,
    Type::Object,
    Type::Late,
    Type::Void,
    Type::Never,
    Type::Mixed,
];
const RESERVED: [&str; 15] =
    ["bool", "false", "float", "int", "null", "parent", "self", "static", "string", "true", "void", "never", "iterable", "object", "mixed"];
const CONFUSABLE: [(&str, Option<&str>); 4] = [("boolean", Some("bool")), ("integer", Some("int")), ("double", Some("float")), ("resource", None)];

pub fn is_reserved(name: &str) -> bool {
    RESERVED.contains(&&*name.to_ascii_lowercase())
}

fn plain(hint: &Type) -> Vec<Type> {
    match hint {
        Type::Bool => vec![Type::True, Type::False],
        Type::Iterable => vec![Type::Array],
        hint => PLAIN.iter().filter(|known| *known == hint).cloned().collect(),
    }
}

fn has_class(hint: &Type) -> bool {
    matches!(hint, Type::Class(_) | Type::Scope | Type::Parent | Type::Iterable)
}

fn is_same_class(left: &Type, right: &Type) -> bool {
    has_class(left) && left.to_string().eq_ignore_ascii_case(&right.to_string())
}

fn joined(members: Vec<Type>) -> Type {
    match <[Type; 1]>::try_from(members) {
        Ok([single]) => single,
        Err(members) if members == [Type::True, Type::False] => Type::Bool,
        Err(members) => Type::Union(members),
    }
}

fn redundant_with_class(intersection: &Type, single: &Type) -> Result<(), String> {
    let Type::Intersection(members) = intersection else { return Ok(()) };
    if members.iter().any(|member| is_same_class(member, single)) {
        return Err(format!("Type {intersection} is redundant as it is more restrictive than type {single}"));
    }

    Ok(())
}

fn redundant_intersections(left: &Type, right: &Type) -> Result<(), String> {
    let (Type::Intersection(first), Type::Intersection(second)) = (left, right) else { return Ok(()) };
    let (small, large, small_type, large_type) = if second.len() < first.len() { (second, first, right, left) } else { (first, second, left, right) };
    if !small.iter().all(|member| large.iter().any(|other| is_same_class(member, other))) {
        return Ok(());
    }

    Err(if small.len() == large.len() {
        format!("Type {small_type} is redundant with type {large_type}")
    } else {
        format!("Type {large_type} is redundant as it is more restrictive than type {small_type}")
    })
}

fn duplicate(known: &[Type], single: &Type) -> Result<(), String> {
    for other in known {
        redundant_with_class(other, single)?;
        if is_same_class(other, single) {
            return Err(format!("Duplicate type {single} is redundant"));
        }
    }

    Ok(())
}

fn check_union(members: &[Type]) -> Result<(), String> {
    let (mut mask, mut classes): (Vec<Type>, Vec<Type>) = (vec![], vec![]);
    for member in members {
        if matches!(member, Type::Intersection(_)) {
            for known in &classes {
                redundant_intersections(member, known)?;
                redundant_with_class(member, known)?;
            }
            classes.push(member.clone());
            continue;
        }
        let single = plain(member);
        if single == [Type::Mixed] {
            return Err("Type mixed can only be used as a standalone type".into());
        }
        let overlap: Vec<_> = single.iter().filter(|kind| mask.contains(kind)).cloned().collect();
        if !overlap.is_empty() {
            return Err(format!("Duplicate type {} is redundant", joined(overlap)));
        }
        let has = |wanted: Type, given: Type| mask.contains(&wanted) && single == [given];
        if has(Type::True, Type::False) || has(Type::False, Type::True) {
            return Err("Type contains both true and false, bool must be used instead".into());
        }
        mask.extend(single);
        if has_class(member) {
            duplicate(&classes, member)?;
            classes.push(member.clone());
        }
    }
    let has_class = classes.iter().any(|class| *class != Type::Iterable);
    if mask.contains(&Type::Object) && (has_class || mask.contains(&Type::Late)) {
        let text = Type::Union(members.to_vec());

        return Err(format!("Type {text} contains both object and a class type, which is redundant"));
    }

    check_alone(&mask, !classes.is_empty())
}

fn check_alone(mask: &[Type], has_class: bool) -> Result<(), String> {
    let is_mixed = has_class || mask.len() > 1;
    if is_mixed && mask.contains(&Type::Void) {
        return Err("Void can only be used as a standalone type".into());
    }
    if is_mixed && mask.contains(&Type::Never) {
        return Err("never can only be used as a standalone type".into());
    }

    Ok(())
}

fn check_intersection(members: &[Type]) -> Result<(), String> {
    for (position, member) in members.iter().enumerate() {
        if !matches!(member, Type::Class(_)) {
            return Err(format!("Type {member} cannot be part of an intersection type"));
        }
        duplicate(&members[..position], member)?;
    }

    Ok(())
}

fn check_nullable(inner: &Type) -> Result<(), String> {
    match inner {
        Type::Mixed => Err("Type mixed cannot be marked as nullable since mixed already includes null".into()),
        Type::Null => Err("null cannot be marked as nullable".into()),
        inner => check_alone(&[plain(inner), vec![Type::Null]].concat(), has_class(inner)),
    }
}

impl Builder<'_, '_> {
    pub fn hint(&self, hint: &Hint) -> Type {
        let line = self.unit.line(hint);
        self.check_names(hint, line);
        let found = self.unit.hint(hint);
        let result = match (hint, &found) {
            (Hint::Nullable(nullable), _) => check_nullable(&self.unit.hint(nullable.hint)),
            (Hint::Union(_), Type::Nullable(inner)) => check_union(&[(**inner).clone(), Type::Null]),
            (_, Type::Union(members)) => members
                .iter()
                .try_for_each(|member| if let Type::Intersection(members) = member { check_intersection(members) } else { Ok(()) })
                .and_then(|()| check_union(members)),
            (_, Type::Intersection(members)) => check_intersection(members),
            _ => Ok(()),
        };
        if let Err(message) = result {
            self.unit.fatal(line, message);
        }

        found
    }

    fn check_names(&self, hint: &Hint, line: Line) {
        match hint {
            Hint::Parenthesized(inner) => self.check_names(inner.hint, line),
            Hint::Nullable(nullable) => self.check_names(nullable.hint, line),
            Hint::Union(union) => {
                self.check_names(union.left, line);
                self.check_names(union.right, line);
            }
            Hint::Intersection(intersection) => {
                self.check_names(intersection.left, line);
                self.check_names(intersection.right, line);
            }
            Hint::Identifier(identifier) => self.check_class_name(identifier, line),
            Hint::Self_(_) => self.check_scope("self", line),
            Hint::Parent(_) => self.check_scope("parent", line),
            Hint::Static(_) => self.check_scope("static", line),
            Hint::Null(_)
            | Hint::True(_)
            | Hint::False(_)
            | Hint::Array(_)
            | Hint::Callable(_)
            | Hint::Void(_)
            | Hint::Never(_)
            | Hint::Float(_)
            | Hint::Bool(_)
            | Hint::Integer(_)
            | Hint::String(_)
            | Hint::Object(_)
            | Hint::Mixed(_)
            | Hint::Iterable(_) => {}
        }
    }

    fn check_class_name(&self, identifier: &Identifier, line: Line) {
        let written = super::super::name(identifier.value());
        let lower = written.to_ascii_lowercase();
        let bare = lower.strip_prefix("namespace\\").or(lower.strip_prefix('\\')).unwrap_or(&lower);
        if matches!(bare, "self" | "parent" | "static") && bare != lower {
            return self.unit.fatal(line, format!("'{written}' is an invalid class name"));
        }
        if is_reserved(bare) && bare != lower {
            return self.unit.fatal(line, format!("Type declaration '{bare}' must be unqualified"));
        }
        if let Some((_, last)) = bare.rsplit_once('\\')
            && is_reserved(last)
        {
            return self.unit.fatal(line, format!("Cannot use \"{}\" as a type name as it is reserved", self.unit.resolved(identifier)));
        }
        let confusable = CONFUSABLE.iter().find(|(word, _)| *word == lower);
        if let Some((_, correct)) = confusable.filter(|_| !self.unit.names.is_imported(identifier)) {
            let extra = if self.unit.namespace.borrow().is_empty() { "" } else { " or import the class with \"use\"" };
            let advice = format!("Write \"\\{}\"{extra} to suppress this warning", self.unit.resolved(identifier));
            let message = match correct {
                Some(correct) => format!("\"{written}\" will be interpreted as a class name. Did you mean \"{correct}\"? {advice}"),
                None => format!("\"{written}\" is not a supported builtin type and will be interpreted as a class name. {advice}"),
            };
            self.unit.notice(line, "Warning", message);
        }
    }
}
