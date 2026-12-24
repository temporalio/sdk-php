use super::At;
use super::expression::Expr;
use std::rc::Rc;

#[derive(Clone, Debug)]
pub struct Statement {
    pub at: At,
    pub kind: Kind,
}

#[derive(Clone, Debug)]
pub enum Kind {
    Expression(Expr),
    Return(Option<Expr>),
    If { clauses: Vec<(Expr, Vec<Statement>)>, otherwise: Vec<Statement> },
    For { init: Vec<Expr>, conditions: Vec<Expr>, advance: Vec<Expr>, body: Vec<Statement> },
    DoWhile { body: Vec<Statement>, condition: Expr },
    Foreach { array: Expr, key: Option<Expr>, value: Box<Expr>, body: Vec<Statement> },
    Break(usize),
    Continue(usize),
    Try { body: Vec<Statement>, catches: Vec<Catch>, finally: Option<Rc<Vec<Statement>>> },
    Switch { subject: Expr, cases: Vec<Case> },
    Unset(Vec<Expr>),
    Block(Vec<Statement>),
    Label(String),
    Goto(String),
    Nothing,
    Unsupported(&'static str),
}

#[derive(Clone, Debug)]
pub struct Catch {
    pub at: At,
    pub classes: Vec<String>,
    pub variable: Option<String>,
    pub body: Vec<Statement>,
}

#[derive(Clone, Debug)]
pub struct Case {
    pub at: At,
    pub condition: Option<Expr>,
    pub body: Vec<Statement>,
}
