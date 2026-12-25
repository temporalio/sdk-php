use crate::ast::{Argument, Arm, At, Cast, Expr, Function, Item, Kind, Node, Operator, Parameter, Shape, Statement};
use crate::callable_value::as_closure;
use crate::function_reference::function_reference;
use crate::library::{LIBRARY, callback_position};
use crate::php::facts;
use crate::types::WORKFLOW;
use std::collections::HashMap;
use std::rc::Rc;

pub const CALLABLE: &str = "callable";

const YIELDED: &str = "yielded";
const FILTER_BY_KEY: i64 = 2;
const FILTER_BY_BOTH: i64 = 1;

pub fn rewritten(node: Node, at: &At) -> Node {
    let Node::Function { name, fallback, arguments } = &node else { return node };
    let function = fallback.as_deref().unwrap_or(name).to_ascii_lowercase();
    if arguments.iter().any(|argument| argument.name.is_some() || matches!(argument.value.node, Node::Unpack(_))) {
        return node;
    }
    let values: Vec<&Expr> = arguments.iter().map(|argument| &argument.value).collect();
    let rewritten = match (function.as_str(), &values[..]) {
        ("array_filter", [Expr { node: Node::Array(items), .. }]) if items.is_empty() => Some(Node::Array(vec![])),
        ("array_filter", [array]) => Some(library("array_filter_true", vec![(*array).clone()])),
        ("array_filter", [array, callback, Expr { node: Node::Int(FILTER_BY_KEY), .. }]) => looped("array_filter_by_key", &[array, callback]),
        ("array_filter", [array, callback, Expr { node: Node::Int(FILTER_BY_BOTH), .. }]) => looped("array_filter_by_both", &[array, callback]),
        ("array_map" | "array_filter", [_, _]) | ("array_reduce", [_, _] | [_, _, _]) => looped(&function, &values),
        ("intval", [value]) => Some(Node::Cast(Cast::Int, Box::new((*value).clone()))),
        ("strval", [value]) => Some(Node::Cast(Cast::String, Box::new((*value).clone()))),
        ("boolval", [value]) => Some(Node::Cast(Cast::Bool, Box::new((*value).clone()))),
        ("floatval" | "doubleval", [value]) => Some(Node::Cast(Cast::Float, Box::new((*value).clone()))),
        ("call_user_func", [callback, rest @ ..]) => called(callback, rest.iter().copied().cloned().map(positional).collect()),
        ("call_user_func_array", [callback, Expr { node: Node::Array(items), .. }]) if items.iter().flatten().all(|item| item.key.is_none()) => {
            called(callback, items.iter().flatten().map(|item| positional(item.value.clone())).collect())
        }
        ("array_splice", [array, _, ..]) if values.iter().all(|value| crate::parser::is_repeatable(value)) => {
            let given: Vec<Expr> = values.iter().copied().cloned().collect();
            let removed = Node::Function { name: "array_slice".into(), fallback: None, arguments: given.iter().take(3).cloned().map(positional).collect() };
            Some(Node::Match {
                subject: Box::new(assigned(array, library("array_splice", given), at)),
                arms: vec![],
                default: Some(Box::new(Expr { at: at.clone(), node: removed })),
            })
        }
        ("preg_match" | "preg_match_all", [pattern, subject, matches]) => {
            let call = Node::Function {
                name: name.clone(),
                fallback: fallback.clone(),
                arguments: vec![positional((*pattern).clone()), positional((*subject).clone())],
            };
            Some(Node::Match {
                subject: Box::new(assigned(matches, library(&function, vec![(*pattern).clone(), (*subject).clone()]), at)),
                arms: vec![],
                default: Some(Box::new(Expr { at: at.clone(), node: call })),
            })
        }
        _ => None,
    };

    rewritten.unwrap_or(node)
}

pub fn statement(expression: Expr) -> Kind {
    let Node::Function { name, fallback, arguments } = &expression.node else { return Kind::Expression(expression) };
    let function = fallback.as_deref().unwrap_or(name).to_ascii_lowercase();
    let [array, rest @ ..] = &arguments[..] else { return Kind::Expression(expression) };
    if arguments.iter().any(|argument| argument.name.is_some() || matches!(argument.value.node, Node::Unpack(_))) {
        return Kind::Expression(expression);
    }
    let at = &expression.at;
    let array = &array.value;
    let others: Vec<Expr> = rest.iter().map(|argument| argument.value.clone()).collect();
    let changed = match (function.as_str(), &others[..]) {
        ("array_walk", [callback]) => {
            let node = looped(&function, &[array, callback]).unwrap_or_else(|| expression.node.clone());
            return Kind::Expression(Expr { at: at.clone(), node });
        }
        ("usort" | "uasort" | "uksort", [callback]) => {
            let positions: &[usize] = if function == "uksort" { &[] } else { &[0, 1] };
            callable(callback, 2).map(|callback| library(&function, vec![array.clone(), with_elements(callback, array, positions)]))
        }
        ("usort" | "uasort" | "uksort" | "preg_match" | "preg_match_all", _) => None,
        ("array_unshift", _) => {
            let first = others.into_iter().map(|value| Some(Item { key: None, value })).collect();
            let merged = vec![positional(Expr { at: at.clone(), node: Node::Array(first) }), positional(array.clone())];
            Some(Node::Function { name: "array_merge".into(), fallback: None, arguments: merged })
        }
        ("array_push", _) => {
            let target = Expr { at: at.clone(), node: Node::Index { array: Box::new(array.clone()), key: None } };
            let pushes = others.into_iter().map(|value| Statement { at: at.clone(), kind: Kind::Expression(assigned(&target, value.node, at)) });
            return Kind::Block(pushes.collect());
        }
        _ if facts(&function).order().is_some() => Some(library(&function, std::iter::once(array.clone()).chain(others).collect())),
        _ => None,
    };

    match changed {
        Some(value) => Kind::Expression(assigned(array, value, at)),
        None => Kind::Expression(expression),
    }
}

pub fn arrow(at: &At, name: &str, arity: usize, body: impl FnOnce(Vec<Argument>) -> Node) -> Node {
    let names: Vec<String> = (0..arity).map(|index| format!("argument_{index}")).collect();
    let parameters = names.iter().map(|name| Parameter {
        at: at.clone(),
        name: name.clone(),
        hint: None,
        default: None,
        variadic: false,
        by_reference: false,
        promoted: false,
        element_of: None,
    });
    let arguments = names.iter().map(|name| positional(Expr { at: at.clone(), node: Node::Variable(name.clone()) })).collect();

    Node::Closure(Rc::new(Function {
        at: at.clone(),
        shape: Shape::Arrow,
        name: name.into(),
        scope: String::new(),
        attributes: vec![],
        parameters: parameters.collect(),
        uses: vec![],
        result: None,
        doc_result: None,
        templates: vec![],
        reference: None,
        body: vec![Statement { at: at.clone(), kind: Kind::Return(Some(Expr { at: at.clone(), node: body(arguments) })) }],
        is_abstract: false,
        is_static: false,
        is_public: true,
        is_private: false,
        pairs: None,
    }))
}

pub fn listed(function: &Function, keys: &HashMap<u32, Expr>) -> Option<Rc<Function>> {
    let mut yields = vec![];
    for statement in &function.body {
        statement.walk(&mut |part| {
            if let Kind::Expression(Expr { at, node: Node::Yield(_) }) = &part.kind {
                yields.push(at.span.start);
            }
        });
    }
    let keyed = yields.iter().filter(|start| keys.contains_key(start)).count();
    if yields.is_empty() || keyed != 0 && keyed != yields.len() || keyed != keys.len() || function.parameters.iter().any(|parameter| parameter.by_reference) {
        return None;
    }
    let at = &function.at;
    let mut body = vec![Statement { at: at.clone(), kind: Kind::Expression(assigned(&pairs(at), Node::Array(vec![]), at)) }];
    body.extend(listed_statements(&function.body, keys)?);
    body.push(Statement { at: at.clone(), kind: Kind::Return(Some(pairs(at))) });

    Some(Rc::new(Function { body, result: None, doc_result: None, ..function.clone() }))
}

pub fn pair(key: Option<&Expr>, value: &Expr) -> Expr {
    let item = |value: &Expr| Item { key: None, value: value.clone() };

    Expr { at: value.at.clone(), node: Node::Array(vec![key.map(item), Some(item(value))]) }
}

fn pairs(at: &At) -> Expr {
    Expr { at: at.clone(), node: Node::Variable(YIELDED.into()) }
}

fn listed_statements(statements: &[Statement], keys: &HashMap<u32, Expr>) -> Option<Vec<Statement>> {
    statements.iter().map(|statement| listed_statement(statement, keys)).collect()
}

fn listed_statement(statement: &Statement, keys: &HashMap<u32, Expr>) -> Option<Statement> {
    let at = &statement.at;
    let is_local = |target: &Expr| matches!(&target.node, Node::Variable(name) if name != YIELDED);
    let kind = match &statement.kind {
        Kind::Nothing => Kind::Nothing,
        Kind::Expression(Expr { at: start, node: Node::Yield(value) }) => {
            let count = Node::Function { name: "count".into(), fallback: None, arguments: vec![positional(pairs(at))] };
            let key = keys.get(&start.span.start).cloned().unwrap_or(Expr { at: at.clone(), node: count });
            let value = value.as_ref().map_or_else(|| Expr { at: at.clone(), node: Node::Null }, |value| (**value).clone());
            let end = Expr { at: at.clone(), node: Node::Index { array: Box::new(pairs(at)), key: None } };
            if !depends_on_locals(&value) {
                return None;
            }
            Kind::Expression(assigned(&end, pair(Some(&key), &value).node, at))
        }
        Kind::Expression(expression) => match &expression.node {
            Node::Assign(target, value) if is_local(target) && depends_on_locals(value) => statement.kind.clone(),
            Node::Compound(operator, target, value) if is_local(target) && !can_fail(*operator) && depends_on_locals(value) => statement.kind.clone(),
            Node::Increment { target, .. } if is_local(target) => statement.kind.clone(),
            _ => return None,
        },
        Kind::Return(value) if value.as_ref().is_none_or(depends_on_locals) => Kind::Return(Some(pairs(at))),
        Kind::If { clauses, otherwise } => Kind::If {
            clauses: clauses
                .iter()
                .map(|(condition, body)| Some((Some(condition.clone()).filter(depends_on_locals)?, listed_statements(body, keys)?)))
                .collect::<Option<_>>()?,
            otherwise: listed_statements(otherwise, keys)?,
        },
        Kind::Foreach { array, key, value, body } if depends_on_locals(array) && is_local(value) && key.as_ref().is_none_or(is_local) => {
            Kind::Foreach { array: array.clone(), key: key.clone(), value: value.clone(), body: listed_statements(body, keys)? }
        }
        Kind::Block(body) => Kind::Block(listed_statements(body, keys)?),
        _ => return None,
    };

    Some(Statement { at: at.clone(), kind })
}

fn can_fail(operator: Operator) -> bool {
    matches!(operator, Operator::Divide | Operator::Modulo | Operator::ShiftLeft | Operator::ShiftRight)
}

fn depends_on_locals(expression: &Expr) -> bool {
    !expression.any(&mut |node| match node {
        Node::Binary(operator, ..) => can_fail(*operator),
        Node::Variable(name) => name == YIELDED,
        Node::Null
        | Node::Bool(_)
        | Node::Int(_)
        | Node::Float(_)
        | Node::String(_)
        | Node::Interpolated(_)
        | Node::ClassConstant { .. }
        | Node::Array(_)
        | Node::Index { key: Some(_), .. }
        | Node::Increment { .. }
        | Node::Negate(_)
        | Node::Not(_)
        | Node::Cast(..)
        | Node::Empty(_)
        | Node::Isset(_)
        | Node::InstanceOf(..)
        | Node::Ternary { .. } => false,
        _ => true,
    })
}

pub fn from_callable(callback: &Expr) -> Option<Node> {
    match &callback.node {
        Node::Closure(_) | Node::MethodReference { .. } => Some(callback.node.clone()),
        Node::Array(items) => match &items[..] {
            [Some(Item { key: None, value: owner }), Some(Item { key: None, value: Expr { node: Node::String(name), .. } })] if !name.contains("::") => {
                match owner.node {
                    Node::Variable(_) | Node::Property { .. } => Some(Node::MethodReference { owner: Box::new(owner.clone()), name: name.clone() }),
                    _ => None,
                }
            }
            _ => None,
        },
        _ => None,
    }
}

fn callable(callback: &Expr, arity: usize) -> Option<Expr> {
    let (callback, name) = match referenced(callback) {
        Some(target) => (target, ""),
        None => (callback, CALLABLE),
    };
    match &callback.node {
        Node::Closure(_) | Node::MethodReference { .. } | Node::Variable(_) | Node::Property { .. } => Some(callback.clone()),
        _ => {
            applied(callback, vec![])?;
            let node = arrow(&callback.at, name, arity, |arguments| applied(callback, arguments).unwrap_or(Node::Null));
            Some(Expr { at: callback.at.clone(), node })
        }
    }
}

fn invoked(callback: &Expr, values: Vec<Expr>) -> Option<Node> {
    let mut callee = callable(callback, values.len())?;
    for (position, value) in values.iter().enumerate() {
        let given = Expr { at: value.at.clone(), node: Node::Array(vec![Some(Item { key: None, value: value.clone() })]) };
        callee = with_elements(callee, &given, &[position]);
    }

    Some(Node::Invoke { callee: Box::new(callee), arguments: values.into_iter().map(positional).collect() })
}

fn with_elements(callback: Expr, array: &Expr, positions: &[usize]) -> Expr {
    let Node::Closure(function) = &callback.node else { return callback };
    let mut function = Function::clone(function);
    let array = Rc::new(array.clone());
    for &position in positions {
        if let Some(parameter) = function.parameters.get_mut(position).filter(|parameter| parameter.hint.is_none() && !parameter.variadic) {
            parameter.element_of = Some(array.clone());
        }
    }

    Expr { at: callback.at, node: Node::Closure(Rc::new(function)) }
}

pub fn called(callback: &Expr, arguments: Vec<Argument>) -> Option<Node> {
    if !names_a_method(callback) {
        return applied(callback, arguments);
    }
    let is_plain = arguments.iter().all(|argument| argument.name.is_none() && !matches!(argument.value.node, Node::Unpack(_)));

    invoked(callback, arguments.into_iter().map(|argument| argument.value).collect()).filter(|_| is_plain)
}

fn names_a_method(callback: &Expr) -> bool {
    match &callback.node {
        Node::String(name) => name.contains("::"),
        Node::Array(items) => matches!(items.first(), Some(Some(Item { value, .. })) if class_name(value).is_some()),
        _ => false,
    }
}

pub fn applied(callback: &Expr, arguments: Vec<Argument>) -> Option<Node> {
    if let Some(target) = referenced(callback) {
        return applied(target, arguments);
    }
    match &callback.node {
        Node::Closure(_) | Node::MethodReference { .. } => Some(Node::Invoke { callee: Box::new(callback.clone()), arguments }),
        Node::String(name) => Some(match name.split_once("::") {
            Some((class, method)) => Node::StaticMethod { class: class.trim_start_matches('\\').into(), name: method.into(), arguments },
            None => rewritten(Node::Function { name: name.trim_start_matches('\\').into(), fallback: None, arguments }, &callback.at),
        }),
        Node::Array(items) => match &items[..] {
            [Some(Item { key: None, value: owner }), Some(Item { key: None, value: Expr { node: Node::String(method), .. } })] if !method.contains("::") => {
                match &owner.node {
                    Node::ClassConstant { .. } | Node::String(_) => Some(Node::StaticMethod { class: class_name(owner)?, name: method.clone(), arguments }),
                    Node::Variable(_) | Node::Property { .. } => Some(Node::Method { owner: Box::new(owner.clone()), name: method.clone(), arguments }),
                    _ => None,
                }
            }
            _ => None,
        },
        _ => None,
    }
}

pub fn class_name(name: &Expr) -> Option<String> {
    match &name.node {
        Node::ClassConstant { class, name } if name == "class" => Some(class.clone()),
        Node::String(class) => Some(class.trim_start_matches('\\').into()),
        _ => None,
    }
}

pub fn static_callable(at: &At, class: String, method: String) -> Expr {
    let item = |node| Some(Item { key: None, value: Expr { at: at.clone(), node } });

    Expr { at: at.clone(), node: Node::Array(vec![item(Node::ClassConstant { class, name: "class".into() }), item(Node::String(method))]) }
}

pub fn reference(at: &At, target: Expr) -> Node {
    if let Some(function) = function_reference(&target) {
        return Node::Closure(Rc::new(Function { reference: Some(Box::new(target)), ..function }));
    }
    let node = arrow(at, "", 1, |mut arguments| {
        let given = arguments.remove(0).value;
        let unpacked = Expr { at: at.clone(), node: Node::Unpack(Box::new(given)) };
        applied(&target, vec![positional(unpacked)]).unwrap_or(Node::Null)
    });
    let Node::Closure(function) = node else { return node };
    let mut function = Function::clone(&function);
    function.parameters[0].variadic = true;
    function.reference = Some(Box::new(target));

    Node::Closure(Rc::new(function))
}

fn referenced(callback: &Expr) -> Option<&Expr> {
    match &callback.node {
        Node::Closure(function) => function.reference.as_deref(),
        _ => None,
    }
}

pub fn delegated(value: Expr) -> Node {
    let wrap = |value: Expr| Expr { at: value.at.clone(), node: Node::YieldFrom(Box::new(value)) };
    match value.node {
        Node::Match { subject, arms, default } => Node::Match {
            subject,
            arms: arms.into_iter().map(|arm| Arm { body: wrap(arm.body), ..arm }).collect(),
            default: default.map(|value| Box::new(wrap(*value))),
        },
        _ => Node::YieldFrom(Box::new(value)),
    }
}

pub fn listed_names(array: &Expr, constants: &HashMap<String, Expr>) -> Option<Vec<Expr>> {
    let array = match &array.node {
        Node::ClassConstant { class, name } if class == "self" => constants.get(name)?,
        _ => array,
    };
    let Node::Array(items) = &array.node else { return None };
    let names = items.iter().map(|item| names(&item.as_ref()?.value)).collect::<Option<Vec<_>>>()?.concat();

    Some(names).filter(|names| !names.is_empty())
}

pub fn names(value: &Expr) -> Option<Vec<Expr>> {
    let all = |values: Vec<&Expr>| values.into_iter().map(names).collect::<Option<Vec<_>>>().map(|names| names.concat());
    match &value.node {
        Node::Ternary { then, otherwise, .. } => all(vec![then, otherwise]),
        Node::Match { arms, default, .. } => all(arms.iter().map(|arm| &arm.body).chain(default.as_deref()).collect()),
        Node::Closure(_) if referenced(value).is_none() => None,
        Node::ClassConstant { name, .. } if name != "class" => None,
        Node::Closure(_) | Node::ClassConstant { .. } | Node::String(_) => Some(vec![value.clone()]),
        Node::Array(items) => match &items[..] {
            [Some(Item { key: None, value: owner }), Some(Item { key: None, value: Expr { node: Node::String(_), .. } })]
                if class_name(owner).is_some() || matches!(&owner.node, Node::Variable(name) if name == "this") =>
            {
                Some(vec![value.clone()])
            }
            _ => None,
        },
        _ => None,
    }
}

pub fn callbacks(method: &str, mut arguments: Vec<Argument>, is_hidden: impl Fn(&Expr) -> bool) -> Vec<Argument> {
    let starts_scope = matches!(method, "async" | "asyncDetached" | "runLocked" | "addCompensation");
    let arity = match method {
        "then" | "catch" | "otherwise" => 1,
        "finally" | "always" | "sideEffect" | "await" | "awaitWithTimeout" => 0,
        _ if starts_scope => 0,
        _ => return arguments,
    };
    for argument in arguments.iter_mut().filter(|argument| !is_hidden(&argument.value)) {
        let is_name = match &argument.value.node {
            Node::String(name) => name.contains("::") || facts(name).is_known(),
            Node::Array(_) | Node::MethodReference { .. } => true,
            _ => referenced(&argument.value).is_some(),
        };
        if starts_scope && !is_library_callable(&argument.value) {
            argument.value = as_closure(argument.value.clone());
            continue;
        }
        let method = from_callable(&argument.value).filter(|node| arity == 0 && matches!(node, Node::MethodReference { .. })).map(|node| match node {
            Node::MethodReference { owner, name }
                if matches!(method, "await" | "awaitWithTimeout" | "sideEffect") && matches!(owner.node, Node::Variable(_)) =>
            {
                arrow(&argument.value.at, "", 0, |arguments| Node::Method { owner, name, arguments })
            }
            node => node,
        });
        if let Some(node) = method.or_else(|| callable(&argument.value, arity).map(|callback| callback.node)).filter(|_| is_name) {
            argument.value.node = node;
        }
    }

    arguments
}

fn is_library_callable(value: &Expr) -> bool {
    match applied(value, vec![]) {
        Some(Node::StaticMethod { class, .. }) => class == WORKFLOW,
        Some(Node::Function { .. }) => true,
        _ => false,
    }
}

fn positional(value: Expr) -> Argument {
    Argument { name: None, value }
}

fn library(name: &str, values: Vec<Expr>) -> Node {
    Node::StaticMethod { class: LIBRARY.into(), name: name.into(), arguments: values.into_iter().map(positional).collect() }
}

fn looped(name: &str, values: &[&Expr]) -> Option<Node> {
    let call = facts(name).callback_loop()?;
    let position = callback_position(name);
    let positions: Vec<usize> = call.element().into_iter().collect();
    let callback = with_elements(callable(values[position], call.arity())?, values[1 - position], &positions);
    let mut values: Vec<Expr> = values.iter().copied().cloned().collect();
    values[position] = callback;

    Some(library(name, values))
}

pub fn assigned(target: &Expr, value: Node, at: &At) -> Expr {
    let value = Expr { at: at.clone(), node: value };

    Expr { at: at.clone(), node: Node::Assign(Box::new(target.clone()), Box::new(value)) }
}
