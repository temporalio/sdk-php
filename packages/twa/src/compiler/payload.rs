use super::accepts::is_class_name;
use super::operators::outside_the_range;
use super::{Compiler, OPAQUE, unsupported};
use crate::ast::{Argument, At, Expr, Hint, Node};
use crate::error::{Error, Result};
use crate::routine::Frame;
use crate::types::{ENCODED_VALUES, Kind, Misbinding, Type, Types, bind, of_value};
use crate::{misuse, tla};
use std::rc::Rc;

impl<'a> Compiler<'a> {
    pub fn show(types: &Types, objects: &crate::types::Objects, value: &str, state: &str, path: &[&str], public: bool, marshalled: bool) -> Option<String> {
        use crate::types::Objects;
        let shown = match objects {
            Objects::None => return Some(format!("Plain({value})")),
            Objects::Unknown => return None,
            Objects::One(class) => {
                if path.contains(&class.as_str()) {
                    return None;
                }
                let path = [path, &[class.as_str()]].concat();
                let mut entries = vec![];
                let mut omits = false;
                for property in types.project.properties(class).ok()?.into_iter().filter(|field| !public || field.is_public) {
                    let name = &property.name;
                    let field = format!("{state}.heap[{value}.object].{}", tla::identifier(name));
                    let kind = types.property(class, name).ok()?;
                    if kind.holds_handle() {
                        return None;
                    }
                    let documented = match (&kind.objects, &property.doc) {
                        (Objects::None, Some(doc)) if kind.kind == Kind::Array => types.documented_list(doc).ok()?.objects,
                        _ => Objects::None,
                    };
                    let is_class = property.hint.as_ref().is_some_and(is_class_hint);
                    let value = format!("Initialized({field})");
                    let mut item = match documented {
                        Objects::None | Objects::Unknown => Self::show(types, &kind.objects, &value, state, &path, public, marshalled && is_class)?,
                        elements => Self::show(types, &elements, &value, state, &path, public, false)?,
                    };
                    if public && !marshalled && property.hint.is_some() && property.default.is_none() {
                        omits = true;
                        item = format!("IF {field} = Uninitialized THEN Uninitialized ELSE {item}");
                    }
                    entries.push(tla::entry(&tla::string(name), &item));
                }
                let field = format!("field{}", path.len());
                let shown = match omits {
                    true => format!("SelectSeq({}, LAMBDA {field} : {field}.value /= Uninitialized)", tla::sequence(entries)),
                    false => tla::sequence(entries),
                };
                match marshalled {
                    true => shown,
                    false => format!("IF HasObject({value}) THEN {shown} ELSE Plain({value})"),
                }
            }
            Objects::Each(_) | Objects::Keys(_) => {
                let index = format!("index{}", path.len());
                let path = [path, &[""]].concat();
                let key = format!("{value}[{index}].key");
                let item = format!("{value}[{index}].value");
                let show = |child| Self::show(types, child, &item, state, &path, public, false);
                let result = if let Objects::Each(child) = objects {
                    show(child)?
                } else if let Objects::Keys(fields) = objects {
                    let mut result = item.clone();
                    for (name, child) in fields.iter() {
                        result = format!("IF ToString({key}) = ToString({}) THEN {} ELSE {result}", tla::key(name), show(child)?);
                    }
                    format!("({result})")
                } else {
                    return None;
                };
                format!("[{index} \\in 1..Len({value}) |-> {}]", tla::entry(&key, &result))
            }
        };
        Some(format!("(IF {value} = Null THEN Null ELSE {shown})"))
    }

    pub(super) fn export(&mut self, value: String, kind: &Type, at: &At) -> Result<String> {
        if kind.kind == Kind::Opaque && kind.class.as_deref() == Some(ENCODED_VALUES) {
            return Ok(tla::sequence([]));
        }
        if kind.is_opaque() && kind.class.as_deref() != Some("string") && kind.objects == crate::types::Objects::None {
            return Ok(OPAQUE.into());
        }
        if kind.is(&[Kind::Throwable, Kind::Closure, Kind::Generator, Kind::Deferred, Kind::Ambiguous]) {
            return unsupported(at, format_args!("payload of the type {}", kind.kind));
        }
        match Self::show(self.types, &kind.objects, &value, &self.state(), &[], true, true) {
            Some(value) => Ok(value),
            None => {
                self.types.hidden_object.set(true);
                Ok(OPAQUE.into())
            }
        }
    }

    pub(super) fn encoded(&mut self, value: String, kind: &Type, at: &At) -> Result<String> {
        if kind.kind == Kind::Ambiguous || kind.holds_handle() {
            self.assume_unknown("the payload of a promise, a scope or a stub", at);
            return Ok(OPAQUE.into());
        }

        self.export(value, kind, at)
    }

    pub(crate) fn payload(&mut self, expressions: &[&Expr], frame: &Rc<Frame>) -> Result<String> {
        let mut result = vec![];
        for (value, expression) in self.operands(expressions, frame)?.into_iter().zip(expressions) {
            let kind = self.types.of(expression, &frame.environment)?;
            result.push(self.encoded(value, &kind, &expression.at)?);
        }

        Ok(tla::sequence(result))
    }

    pub(crate) fn argument_payload(&mut self, class: &str, name: &str, arguments: &[Argument], frame: &Rc<Frame>, at: &At) -> Result<Option<String>> {
        let expressions: Vec<_> = arguments.iter().map(|argument| &argument.value).collect();
        let method = self.project.method_at(at, class, name)?;
        let owner = self.project.scope(class, &method)?;
        if arguments.iter().all(|argument| argument.name.is_none()) {
            let payload = self.payload(&expressions, frame)?;
            if let Some(receiver) = self.receiver_kind(class)?
                && let Some(message) = misuse::too_few_arguments(receiver, &owner, &method.name, &method.parameters, arguments)
            {
                self.report_misuse(misuse::ARGUMENT_COUNT, &message, at)?;
            }
            return Ok(Some(payload));
        }
        let bound = match bind(&method.parameters, arguments) {
            Ok(bound) => bound,
            Err(Misbinding::Repeated(name)) => return self.overwrites(&name, frame, at).map(|_| None),
            Err(Misbinding::Overwrites(_) | Misbinding::Unknown(..)) if arguments.len() > method.parameters.len() => {
                self.values(arguments, frame)?;
                let message = misuse::too_many_arguments(&owner, &method.name, method.parameters.len(), arguments.len());
                return self.misuse(misuse::INVALID_ARGUMENT, &message, frame, at).map(|_| None);
            }
            Err(Misbinding::Overwrites(name)) => {
                self.values(arguments, frame)?;
                let message = misuse::conflicting_argument(&owner, &method.name, &method.parameters, &name);
                return self.misuse(misuse::INVALID_ARGUMENT, &message, frame, at).map(|_| None);
            }
            Err(Misbinding::Unknown(name, at)) => return unsupported(&at, format_args!("named argument ${name} that the method does not declare")),
            Err(Misbinding::Refused(at, reason)) => return unsupported(&at, reason),
        };
        let mut values = vec![];
        for (value, expression) in self.operands(&expressions, frame)?.into_iter().zip(&expressions) {
            let kind = self.types.of(expression, &frame.environment)?;
            values.push(self.encoded(value, &kind, &expression.at)?);
        }
        let mut ordered = vec![];
        for (parameter, given) in method.parameters.iter().zip(bound) {
            let value = match (given, &parameter.default) {
                (Some(index), _) => values[index].clone(),
                (None, Some(default)) => {
                    let value = self.project.evaluate(default, &owner)?;
                    if tla::outside_the_model(&value).is_some() {
                        return Err(outside_the_range(&default.at));
                    }
                    self.export(tla::literal(&value), &of_value(&value), &default.at)?
                }
                (None, None) => return self.misuse(misuse::INVALID_ARGUMENT, &misuse::missing_argument(&parameter.name), frame, at).map(|_| None),
            };
            ordered.push(value);
        }

        Ok(Some(tla::sequence(ordered)))
    }

    pub(crate) fn array_payload(&mut self, expression: Option<&Expr>, frame: &Rc<Frame>) -> Result<String> {
        match expression.map(|expression| (&expression.node, &expression.at)) {
            None => Ok(tla::sequence([])),
            Some((Node::Array(items), _)) => self.payload(&items.iter().flatten().map(|item| &item.value).collect::<Vec<_>>(), frame),
            Some((_, at)) => Err(Error::at(at, "The arguments must be an array literal")),
        }
    }
}

fn is_class_hint(hint: &Hint) -> bool {
    match hint {
        Hint::Name(name) => is_class_name(name),
        Hint::Nullable(hint) => is_class_hint(hint),
        _ => false,
    }
}
