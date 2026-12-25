use crate::ast::{Argument, At, Expr, Node};
use crate::compiler::{Compiler, NULL, OPAQUE, unsupported};
use crate::error::Result;
use crate::routine::Frame;
use crate::tla;
use crate::types::{EXECUTION, Environment, Kind, Type, Types, UNTYPED, constant};
use std::rc::Rc;

pub const TYPED_ATTRIBUTES: &str = "Temporal\\Common\\TypedSearchAttributes";

const INFO: &str = "Temporal\\Workflow\\WorkflowInfo";
const TYPE: &str = "Temporal\\Workflow\\WorkflowType";
const UUID: &str = "Ramsey\\Uuid\\UuidInterface";
pub const ATTRIBUTE_KEY: &str = "Temporal\\Common\\SearchAttributes\\SearchAttributeKey";
const CHANGING_FIELDS: [&str; 3] = ["memo", "searchAttributes", "typedSearchAttributes"];
const FIELDS_OF_A_TASK: [&str; 3] = ["historyLength", "historySize", "shouldContinueAsNew"];

struct Entry {
    field: &'static str,
    name: String,
    of: String,
}

pub fn field(owner: &Type, name: &str) -> Option<Type> {
    match (owner.class.as_deref()?, name) {
        (TYPE, "name") => Some(Kind::String.into()),
        (INFO, "memo" | "searchAttributes") => Some(Type::opaque(UNTYPED).or_null()),
        ("DateInterval", _) if owner.is_opaque() => Some(Type::opaque(UNTYPED)),
        _ => None,
    }
}

pub fn is_attribute_getter(owner: &Type, name: &str) -> bool {
    owner.class.as_deref() == Some(TYPED_ATTRIBUTES) && matches!(name, "get" | "offsetGet")
}

pub fn type_name(compiler: &Compiler, owner: &Type, name: &str) -> Result<Option<String>> {
    if owner.class.as_deref() != Some(TYPE) || name != "name" {
        return Ok(None);
    }

    compiler.project.workflow(&compiler.workflow).map(|workflow| Some(workflow.name))
}

pub fn keeps_its_value(owner: &Type, name: &str) -> bool {
    owner.class.as_deref() != Some(INFO) || !CHANGING_FIELDS.contains(&name)
}

pub fn changes_between_tasks(owner: &Type, name: &str) -> bool {
    owner.class.as_deref() == Some(INFO) && FIELDS_OF_A_TASK.contains(&name)
}

pub fn is_suggestion(owner: &Type, name: &str) -> bool {
    owner.class.as_deref() == Some(INFO) && name == "shouldContinueAsNew"
}

pub fn is_fixed(kind: &Type) -> bool {
    kind.is_opaque() && matches!(kind.class.as_deref(), Some(INFO | TYPE | EXECUTION | UUID))
}

pub fn is_getter(owner: &Type, name: &str) -> bool {
    match owner.class.as_deref() {
        Some(EXECUTION) => matches!(name, "getID" | "getRunID"),
        Some(UUID) => true,
        _ => false,
    }
}

pub fn read(compiler: &mut Compiler, expression: &Expr, frame: &Rc<Frame>) -> Result<Option<String>> {
    let Some(entry) = entry(compiler.types, expression, &frame.environment)? else { return Ok(None) };
    compiler.types.read_back(entry.field);
    compiler.add_field(entry.field, "<<>>");
    compiler.assume_unknown(&format!("the value of {} at the start of the run", entry.name), &expression.at);
    let (name, of) = (tla::string(&entry.name), tla::string(&entry.of));

    Ok(Some(format!("WrittenEntry({}.{}, {name}, {of})", compiler.state(), entry.field)))
}

fn entry(types: &Types, expression: &Expr, environment: &Rc<Environment>) -> Result<Option<Entry>> {
    let (list, key) = match &expression.node {
        Node::Index { array, key: Some(key) } => (array, &**key),
        Node::Method { owner, name, arguments } if name == "get" && arguments.len() == 1 => (owner, &arguments[0].value),
        _ => return Ok(None),
    };
    let Node::Property { owner, name, .. } = &list.node else { return Ok(None) };
    if types.of(owner, environment)?.class.as_deref() != Some(INFO) {
        return Ok(None);
    }

    Ok(match name.as_str() {
        "memo" => text(types, key, environment).map(|name| Entry { field: "memo", name, of: String::new() }),
        "searchAttributes" => text(types, key, environment).map(|name| Entry { field: "searchAttributes", name, of: String::new() }),
        "typedSearchAttributes" => attribute_key(types, key, environment).map(|(name, of)| Entry { field: "typedSearchAttributes", name, of }),
        _ => None,
    })
}

fn text(types: &Types, key: &Expr, environment: &Environment) -> Option<String> {
    let key = constant(key, &environment.function);

    types.project.text(key, environment.constant_scope(key)).ok()
}

fn attribute_key(types: &Types, key: &Expr, environment: &Environment) -> Option<(String, String)> {
    match &constant(key, &environment.function).node {
        Node::StaticMethod { class, name, arguments } if class == ATTRIBUTE_KEY && name.starts_with("for") => {
            Some((text(types, &arguments.first()?.value, environment)?, name.clone()))
        }
        _ => None,
    }
}

pub fn upsert_memo_type() -> Type {
    Kind::Null.into()
}

pub fn upsert_memo(compiler: &mut Compiler, arguments: &[Argument], frame: &Rc<Frame>, at: &At) -> Result<String> {
    let (sends, updates) = updates("upsertMemo", compiler, arguments, frame, at)?;

    upsert(compiler, "UpsertMemo", "memo", sends, updates, frame, at)
}

pub fn upsert_search_attributes_type() -> Type {
    Kind::Null.into()
}

pub fn upsert_search_attributes(compiler: &mut Compiler, arguments: &[Argument], frame: &Rc<Frame>, at: &At) -> Result<String> {
    let (sends, updates) = updates("upsertSearchAttributes", compiler, arguments, frame, at)?;

    upsert(compiler, "UpsertWorkflowSearchAttributes", "searchAttributes", sends, updates, frame, at)
}

pub fn upsert_typed_search_attributes_type() -> Type {
    Kind::Null.into()
}

pub fn upsert_typed_search_attributes(compiler: &mut Compiler, arguments: &[Argument], frame: &Rc<Frame>, at: &At) -> Result<String> {
    let updates = typed_updates(compiler, arguments, frame)?;
    if arguments.is_empty() {
        return Ok(NULL.into());
    }

    upsert(compiler, "UpsertWorkflowTypedSearchAttributes", "typedSearchAttributes", tla::boolean(true).into(), updates, frame, at)
}

fn updates(name: &str, compiler: &mut Compiler, arguments: &[Argument], frame: &Rc<Frame>, at: &At) -> Result<(String, String)> {
    let [values] = arguments else { return unsupported(at, format_args!("arguments of Workflow::{name}()")) };
    let kind = compiler.types.of(&values.value, &frame.environment)?;
    if kind.kind != Kind::Array || kind.nullable {
        return unsupported(at, format_args!("array of Workflow::{name}() that the model does not know"));
    }
    let place = compiler.slot(frame, "values");
    let value = compiler.expression(&values.value, frame)?;
    compiler.store(&place, &value, at)?;
    let value = compiler.load(&place);
    let entry = format!("[name |-> {value}[i].key, of |-> \"\", value |-> {value}[i].value]");

    Ok((format!("Len({value}) > 0"), format!("[i \\in 1..Len({value}) |-> {entry}]")))
}

fn upsert(compiler: &mut Compiler, command: &str, field: &'static str, sends: String, updates: String, frame: &Rc<Frame>, at: &At) -> Result<String> {
    compiler.locate(command, "", at);
    let mut operation = vec![("command", tla::string(command)), ("sends", sends)];
    if compiler.types.is_read_back(field) {
        compiler.add_field(field, "<<>>");
        operation.push(("field", tla::string(field)));
        operation.push(("updates", updates));
    }

    compiler.call("upsert", operation, frame, at)
}

fn typed_updates(compiler: &mut Compiler, arguments: &[Argument], frame: &Rc<Frame>) -> Result<String> {
    let mut updates = Some(vec![]);
    for argument in arguments {
        let update = match &argument.value.node {
            Node::Method { owner, name, arguments } if name == "valueSet" && arguments.len() == 1 => {
                attribute_key(compiler.types, owner, &frame.environment).map(|key| (key, Some(&arguments[0].value)))
            }
            Node::Method { owner, name, .. } if name == "valueUnset" => attribute_key(compiler.types, owner, &frame.environment).map(|key| (key, None)),
            _ => None,
        };
        let value = match update {
            Some((_, None)) => NULL.into(),
            Some((_, Some(value))) if !compiler.types.of(value, &frame.environment)?.is_opaque() => compiler.expression(value, frame)?,
            _ => compiler.opaque(&[&argument.value], frame)?,
        };
        updates = updates.zip(update).map(|(mut updates, ((name, of), _))| {
            updates.push(tla::record(&[("name", tla::string(&name)), ("of", tla::string(&of)), ("value", value)]));
            updates
        });
    }

    Ok(updates.map_or_else(|| OPAQUE.into(), tla::sequence))
}
