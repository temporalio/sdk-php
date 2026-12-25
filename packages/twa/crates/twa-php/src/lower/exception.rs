use super::Builder;
use super::jump::{Control, Final, THROWN};
use crate::language::{Operator, function};
use crate::late::{ClassReference, Instruction, Late};
use mago_syntax::cst::{Hint, Throw, Try, TryCatchClause, TryFinallyClause};
use twa_ir::graph::{BlockId, End, Line, Operand, Register};

const THROWABLE: &str = "Throwable";
const IS_OBJECT: &str = "is_object";

impl Builder<'_, '_> {
    pub fn throw(&mut self, throw: &Throw) -> Operand {
        let (value, line) = (self.expression(throw.exception), self.unit.line(throw));
        let controls = self.controls.clone();
        for control in controls[self.guarded_from..].iter().rev() {
            if let Control::Loop { iterator: Some(iterator), .. } = control {
                self.free(*iterator, line);
            }
        }
        let throwable = vec![ClassReference::Named(THROWABLE.into())];
        self.expect(Late::InstanceOf(value.clone(), throwable).into(), line, |builder| {
            let is_object = Instruction::Compute(function(IS_OBJECT).expect("a function of PHP").row(), vec![value.clone()]);
            builder.expect(is_object, line, |builder| builder.throw_error("Can only throw objects", line));
            builder.throw_error("Cannot throw objects that do not implement Throwable", line);
        });
        self.end(End::Throw(value), line);

        Operand::NULL
    }

    fn expect(&mut self, condition: Instruction, line: Line, otherwise: impl FnOnce(&mut Self)) {
        let test = self.emit(condition, line);
        let (good, bad) = (self.block(), self.block());
        self.branch(test, good, bad, line);
        self.start(bad);
        otherwise(self);
        self.start(good);
    }

    fn throw_error(&mut self, message: &str, line: Line) {
        let error = self.emit(Instruction::Compute(Operator::Throwable.row(), vec![Operand::text("Error"), Operand::text(message), Operand::NULL]), line);
        self.end(End::Throw(error), line);
    }

    pub fn try_statement(&mut self, statement: &Try) {
        let line = self.unit.line(statement);
        if statement.catch_clauses.is_empty() && statement.finally_clause.is_none() {
            return self.unit.fatal(line, "Cannot use try without catch or finally");
        }
        match &statement.finally_clause {
            Some(clause) => self.with_finally(clause, line, |builder| builder.guarded(statement, line)),
            None => self.guarded(statement, line),
        }
    }

    fn guarded(&mut self, statement: &Try, line: Line) {
        if statement.catch_clauses.is_empty() {
            return self.statements(statement.block.statements.as_slice());
        }
        let (outer, catch, end) = (self.handler, self.block(), self.block());
        let error = self.register();
        self.handler = Some(catch);
        let outer_guard = std::mem::replace(&mut self.guarded_from, self.controls.len());
        let body = self.block();
        self.jump_into(body, line);
        self.statements(statement.block.statements.as_slice());
        self.jump(end, line);
        self.handler = outer;
        self.guarded_from = outer_guard;
        self.start(catch);
        self.blocks[catch].error = Some(error);
        for clause in statement.catch_clauses.iter() {
            self.catch(clause, error, end);
        }
        self.end(End::Throw(Operand::Register(error)), line);
        self.start(end);
    }

    fn catch(&mut self, clause: &TryCatchClause, error: Register, end: BlockId) {
        let line = self.unit.line(clause);
        let mut classes = vec![];
        self.caught(&clause.hint, &mut classes);
        let test = self.emit(Late::InstanceOf(Operand::Register(error), classes), line);
        let (body, next) = (self.block(), self.block());
        self.branch(test, body, next, line);
        self.start(body);
        if let Some(variable) = &clause.variable {
            let place = self.direct(variable.name);
            self.store(place, Operand::Register(error), line);
        }
        self.statements(clause.block.statements.as_slice());
        self.jump(end, line);
        self.start(next);
    }

    fn caught(&mut self, hint: &Hint, classes: &mut Vec<ClassReference>) {
        match hint {
            Hint::Identifier(identifier) => classes.push(ClassReference::Named(self.unit.resolved(identifier))),
            Hint::Union(union) => {
                self.caught(union.left, classes);
                self.caught(union.right, classes);
            }
            Hint::Parenthesized(_)
            | Hint::Self_(_)
            | Hint::Static(_)
            | Hint::Parent(_)
            | Hint::Void(_)
            | Hint::Never(_)
            | Hint::Float(_)
            | Hint::Bool(_)
            | Hint::Integer(_)
            | Hint::String(_)
            | Hint::Object(_)
            | Hint::Mixed(_)
            | Hint::Iterable(_)
            | Hint::Nullable(_)
            | Hint::Intersection(_)
            | Hint::Null(_)
            | Hint::True(_)
            | Hint::False(_)
            | Hint::Array(_)
            | Hint::Callable(_) => self.unit.unknown(self.unit.line(hint), "PHP does not accept this type in a catch"),
        }
    }

    fn with_finally(&mut self, clause: &TryFinallyClause, line: Line, body: impl FnOnce(&mut Self)) {
        let final_line = self.unit.line(clause);
        let (way, carried) = (self.register(), self.register());
        let (entry, dispatch, raised, abandoned, end) = (self.block(), self.block(), self.block(), self.block(), self.block());
        let (outer_handler, outer_abandon) = (self.handler, self.abandon);
        let index = self.finals.len();
        self.finals.push(Final { entry, dispatch, way, carried, outer_handler, outer_abandon, line: final_line, relays: vec![] });

        self.controls.push(Control::Finally(index));
        self.handler = Some(raised);
        self.abandon = Some(abandoned);
        let outer_guard = std::mem::replace(&mut self.guarded_from, self.controls.len());
        let inner = self.block();
        self.jump_into(inner, line);
        body(self);
        self.enter_final(index, end, line);
        self.start(abandoned);
        self.leave(0, line, &mut |builder| builder.end(End::Return(Operand::ABSENT), line));
        self.controls.pop();
        self.handler = outer_handler;
        self.abandon = outer_abandon;

        self.start(raised);
        self.blocks[raised].error = Some(carried);
        self.copy_into(way, Operand::int(THROWN), line);
        self.jump(entry, line);

        let (replaced, later) = (self.block(), self.register());
        self.handler = Some(replaced);
        self.start(entry);
        self.controls.push(Control::Cleanup);
        self.guarded_from = self.controls.len();
        self.statements(clause.block.statements.as_slice());
        self.controls.pop();
        self.guarded_from = outer_guard;
        self.jump(dispatch, final_line);
        self.handler = outer_handler;
        self.start(replaced);
        self.blocks[replaced].error = Some(later);
        self.chain_errors(way, carried, later, final_line);
        self.start(end);
    }

    fn chain_errors(&mut self, way: Register, carried: Register, later: Register, line: Line) {
        let test = self.compute(Operator::Identical, vec![Operand::Register(way), Operand::int(THROWN)], line);
        let (chained, raise) = (self.block(), self.block());
        self.branch(test, chained, raise, line);
        self.start(chained);
        self.compute(Operator::Chain, vec![Operand::Register(later), Operand::Register(carried)], line);
        self.jump_into(raise, line);
        self.end(End::Throw(Operand::Register(later)), line);
    }
}
