use crate::ast::{Argument, At, Class, ClassKind, Expr, Function, Hint, Kind, Node, Parameter, Shape, Statement};
use crate::php::{CallbackLoop, Given, Gives, callback_loops};
use std::rc::Rc;

pub const LIBRARY: &str = "Twa\\Library";
pub const LIBRARY_FILE: &str = "Library.php";
const ITEMS: &str = "items";
const CALLBACK: &str = "callback";
const KEY: &str = "key";
const ITEM: &str = "item";
const RESULT: &str = "result";
const INITIAL: &str = "initial";

struct Builder {
    at: At,
}

pub fn loops() -> Class {
    let builder = Builder { at: At { file: LIBRARY_FILE.into(), line: 1, span: 0..0 } };
    let methods = callback_loops().map(|row| builder.function(row)).chain([builder.true_elements(), builder.yielded_elements()]);

    Class {
        name: LIBRARY.into(),
        file: LIBRARY_FILE.into(),
        line: 1,
        kind: ClassKind::Class,
        attributes: vec![],
        parents: vec![],
        base: None,
        traits: vec![],
        methods: methods.map(Rc::new).collect(),
        properties: vec![],
        constants: vec![],
        doc_methods: vec![],
        aliases: vec![],
        is_abstract: false,
        is_final: true,
        is_readonly: false,
        invalid: None,
    }
}

impl Builder {
    fn function(&self, row: &CallbackLoop) -> Function {
        let given = match row.given {
            Given::Element => vec![ITEM],
            Given::Key => vec![KEY],
            Given::ElementAndKey => vec![ITEM, KEY],
            Given::CarryAndElement => vec![RESULT, ITEM],
        };
        let arguments = given.into_iter().map(|name| Argument { name: None, value: self.variable(name) }).collect();
        let called = self.value(Node::Invoke { callee: Box::new(self.variable(CALLBACK)), arguments });
        let step = match row.gives {
            Gives::Results => self.assign(self.entry(), called),
            Gives::Subset => self.keep_if(called),
            Gives::Carry => self.assign(self.variable(RESULT), called),
            Gives::Nothing => self.statement(Kind::Expression(called)),
        };
        let mut parameters = vec![self.parameter(ITEMS, Some("array")), self.parameter(CALLBACK, Some("callable"))];
        if callback_position(row.name) == 0 {
            parameters.reverse();
        }
        let start = match row.gives {
            Gives::Carry => {
                parameters.push(Parameter { default: Some(self.value(Node::Null)), ..self.parameter(INITIAL, None) });
                Some(self.variable(INITIAL))
            }
            Gives::Nothing => None,
            Gives::Results | Gives::Subset => Some(self.value(Node::Array(vec![]))),
        };

        self.method(row.name, parameters, start, step)
    }

    fn true_elements(&self) -> Function {
        let start = self.value(Node::Array(vec![]));

        self.method("array_filter_true", vec![self.parameter(ITEMS, Some("array"))], Some(start), self.keep_if(self.variable(ITEM)))
    }

    fn yielded_elements(&self) -> Function {
        let step = self.value(Node::Yield(Some(Box::new(self.variable(ITEM)))));

        self.method("each", vec![self.parameter(ITEMS, Some("array"))], None, self.statement(Kind::Expression(step)))
    }

    fn method(&self, name: &str, parameters: Vec<Parameter>, start: Option<Expr>, step: Statement) -> Function {
        let each = Kind::Foreach { array: self.variable(ITEMS), key: Some(self.variable(KEY)), value: Box::new(self.variable(ITEM)), body: vec![step] };
        let has_result = start.is_some();
        let mut body: Vec<Statement> = start.map(|start| self.assign(self.variable(RESULT), start)).into_iter().collect();
        body.push(self.statement(each));
        if has_result {
            body.push(self.statement(Kind::Return(Some(self.variable(RESULT)))));
        }

        Function {
            at: self.at.clone(),
            shape: Shape::Method,
            name: name.into(),
            attributes: vec![],
            parameters,
            uses: vec![],
            result: None,
            doc_result: None,
            templates: vec![],
            reference: None,
            body,
            is_abstract: false,
            is_static: true,
            is_public: true,
            is_private: false,
            pairs: None,
            scope: LIBRARY.into(),
        }
    }

    fn keep_if(&self, condition: Expr) -> Statement {
        let keep = self.assign(self.entry(), self.variable(ITEM));

        self.statement(Kind::If { clauses: vec![(condition, vec![keep])], otherwise: vec![] })
    }

    fn entry(&self) -> Expr {
        self.value(Node::Index { array: Box::new(self.variable(RESULT)), key: Some(Box::new(self.variable(KEY))) })
    }

    fn assign(&self, target: Expr, value: Expr) -> Statement {
        self.statement(Kind::Expression(self.value(Node::Assign(Box::new(target), Box::new(value)))))
    }

    fn parameter(&self, name: &str, hint: Option<&str>) -> Parameter {
        Parameter {
            at: self.at.clone(),
            name: name.into(),
            hint: hint.map(|name| Hint::Name(name.into())),
            default: None,
            variadic: false,
            by_reference: false,
            promoted: false,
            element_of: None,
        }
    }

    fn variable(&self, name: &str) -> Expr {
        self.value(Node::Variable(name.into()))
    }

    fn value(&self, node: Node) -> Expr {
        Expr { at: self.at.clone(), node }
    }

    fn statement(&self, kind: Kind) -> Statement {
        Statement { at: self.at.clone(), kind }
    }
}

pub fn callback_position(name: &str) -> usize {
    usize::from(name != "array_map")
}
