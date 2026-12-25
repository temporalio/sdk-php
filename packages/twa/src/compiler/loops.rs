use super::conditions::target_variable;
use super::guesses::Question;
use super::order::is_write;
use super::{Compiler, MOST_ROUNDS, NULL, OPAQUE, place, unsupported};
use crate::ast::{At, Expr, Kind as StatementKind, Node, Statement};
use crate::compiler::guesses::AT_MOST;
use crate::error::{Action, CANNOT_CHECK, Error, Result, UNTYPED_RESULT};
use crate::library::LIBRARY_FILE;
use crate::parser::REFERENCE_KEY;
use crate::routine::{Control, Frame, Place};
use crate::tla;
use crate::types::{Kind, Type};
use std::rc::Rc;

#[derive(Clone)]
pub(super) struct Rounds {
    pub(super) count: Place,
    pub(super) asked: Place,
}

impl<'a> Compiler<'a> {
    pub(super) fn repeat(&mut self, init: &[Expr], conditions: &[Expr], advance: &[Expr], body: &[Statement], frame: &Rc<Frame>, at: &At) -> Result<()> {
        for expression in init {
            self.expression(expression, frame)?;
        }
        let (head, inner, next, end) = (self.next(frame, at), self.next(frame, at), self.next(frame, at), self.next(frame, at));
        let before = self.block.clone();
        if body.iter().any(|statement| statement.any(&mut |node| is_write(node) || matches!(node, Node::Yield(_) | Node::YieldFrom(_)))) {
            self.follow_exits(conditions, body, before.as_ref(), at);
        }
        self.jump(&head, &head, at)?;
        self.loops += 1;
        let (condition, rounds) = self.loop_condition(conditions, suspends_each_round(body), frame, at)?;
        self.branch(&condition, &inner, &end, &inner, at)?;
        if let Some(rounds) = rounds {
            self.count_rounds(before.as_deref(), &rounds, MOST_ROUNDS, frame, at)?;
        }
        let spins = init.is_empty() && advance.is_empty() && !suspends_each_round(body);
        let outer = std::mem::replace(&mut self.spinning, spins);
        self.looped(body, &end, &next, frame)?;
        self.spinning = outer;
        self.jump(&next, &next, at)?;
        for expression in advance {
            self.expression(expression, frame)?;
        }
        self.loops -= 1;

        self.jump(&head, &end, at)
    }

    pub(super) fn repeat_after(&mut self, body: &[Statement], condition: &Expr, frame: &Rc<Frame>, at: &At) -> Result<()> {
        let (head, next, end) = (self.next(frame, at), self.next(frame, at), self.next(frame, at));
        let before = self.block.clone();
        self.jump(&head, &head, at)?;
        self.loops += 1;
        let outer = std::mem::replace(&mut self.spinning, !suspends_each_round(body));
        self.looped(body, &end, &next, frame)?;
        self.spinning = outer;
        self.jump(&next, &next, at)?;
        let (condition, rounds) = self.loop_condition(std::slice::from_ref(condition), suspends_each_round(body), frame, at)?;
        self.loops -= 1;
        let Some(rounds) = rounds else {
            return self.branch(&condition, &head, &end, &end, at);
        };
        let again = self.next(frame, at);
        self.branch(&condition, &again, &end, &again, at)?;
        self.count_rounds(before.as_deref(), &rounds, MOST_ROUNDS - 1, frame, at)?;

        self.jump(&head, &end, at)
    }

    pub(super) fn loop_condition(&mut self, conditions: &[Expr], is_suspended: bool, frame: &Rc<Frame>, at: &At) -> Result<(String, Option<Rounds>)> {
        let outer = (std::mem::replace(&mut self.looping, &*at.file != LIBRARY_FILE), self.rounds.take());
        let spinning = std::mem::replace(&mut self.spinning, !is_suspended);
        let mut condition = tla::boolean(true).to_string();
        for expression in conditions {
            condition = self.truth(expression, frame)?;
        }
        let rounds = self.rounds.take();
        (self.looping, self.rounds) = outer;
        self.spinning = spinning;
        if rounds.is_some() {
            self.bound_loop(" in which its condition uses a value that the model does not know", at);
        }

        Ok((condition, rounds))
    }

    pub(super) fn count_rounds(&mut self, before: Option<&str>, rounds: &Rounds, most: usize, frame: &Rc<Frame>, at: &At) -> Result<()> {
        if let Some(block) = before.and_then(|name| self.blocks.get_mut(name)) {
            block.append(&rounds.count.write(&block.state, "0"));
            block.append(&rounds.asked.write(&block.state, tla::boolean(false)));
        }
        let (stop, inner) = (self.next(frame, at), self.next(frame, at));
        let is_last = format!("{} /\\ {} >= {most}", self.load(&rounds.asked), self.load(&rounds.count));
        self.branch(&is_last, &stop, &inner, &stop, at)?;
        self.finish("cut", vec![("loop", tla::string(&more_rounds(self.shown(at))))], &[], &inner, at)?;
        self.store(&rounds.count, &format!("{} + (IF {} THEN 1 ELSE 0)", self.load(&rounds.count), self.load(&rounds.asked)), at)?;
        self.store(&rounds.asked, tla::boolean(false), at)
    }

    fn bound_loop(&mut self, reason: &str, at: &At) {
        let at = &self.shown(at).clone();
        let rounds = more_rounds(at);
        if !self.bounded_loops.contains(&rounds) {
            self.bounded_loops.push(rounds);
        }
        if !self.merged {
            self.assume(format!("{AT_MOST} {MOST_ROUNDS} rounds of the loop in {}{reason}.", place(at)));
        }
    }

    pub(super) fn looped(&mut self, body: &[Statement], exit: &str, next: &str, frame: &Rc<Frame>) -> Result<()> {
        frame.controls.borrow_mut().push(Control::Loop { exit: exit.into(), next: next.into() });
        self.statements(body, frame)?;
        frame.controls.borrow_mut().pop();

        Ok(())
    }

    pub(super) fn iterate(&mut self, array: &Expr, key: Option<&Expr>, value: &Expr, body: &[Statement], frame: &Rc<Frame>, at: &At) -> Result<()> {
        if let Some(called) = self.types.listed(array, &frame.environment)?
            && let Node::Method { owner, name, arguments } = &array.node
        {
            let kind = self.types.returned(&called)?;
            let is_nullable = self.types.of(owner, &frame.environment)?.nullable;
            let owner = self.receiver(owner, name, is_nullable, frame, at)?;
            let pairs = self.inline_function(called, owner, arguments, false, frame, at)?;
            return self.iterate_list((&pairs, &kind), None, &crate::prelude::pair(key, value), body, frame, at);
        }
        let kind = self.types.of(array, &frame.environment)?;
        if let Some(element) = self.types.unknown_element(&kind)? {
            return self.iterate_unknown((array, &element), key, value, body, frame, at);
        }
        if kind.kind != Kind::Array {
            if let Some(name) = self.types.untyped_operation(array, &frame.environment)? {
                return Err(Error::refused(at, format!("Unsupported foreach over the result of {name}, which has no declared type"), &UNTYPED_RESULT));
            }
            if let Some(name) = self.types.operation_name(array, &frame.environment)? {
                let results = format!("\"results\": {{\"{name}\": [<result>]}}");
                let cause = if kind.is_opaque() { "for which the tool has no value" } else { "which has no declared type" };
                return Err(Error::refused(at, format!("Unsupported foreach over the result of {name}, {cause}"), &Action::Give(&results)));
            }
            if kind.is_opaque() {
                let (origin, _) = self.types.unknown_origin(array, &frame.environment)?;
                let source = origin.strip_prefix("on ").map_or_else(|| format!("the value of {origin}"), str::to_string);
                return Err(Error::refused(
                    at,
                    format!("Unsupported foreach over {source}, so the model does not know the count of iterations"),
                    &CANNOT_CHECK,
                ));
            }
            let typed = Action::Change("an array with a declared item type, for example the docblock @var list<string>");
            return Err(Error::refused(at, format!("Unsupported foreach over the type {}", kind.kind), &typed));
        }
        if let (Node::Variable(key), Node::Function { arguments, .. }) = (&value.node, &array.node)
            && key.starts_with(REFERENCE_KEY)
            && arguments.iter().filter_map(|argument| target_variable(&argument.value)).any(|name| self.place(name, frame).is_some_and(|place| place.is_cell))
        {
            return unsupported(at, "foreach by reference of an array that a closure captures by reference");
        }
        let array = self.expression(array, frame)?;

        self.iterate_list((&array, &kind), key, value, body, frame, at)
    }

    fn iterate_unknown(
        &mut self,
        (array, element): (&Expr, &Type),
        key: Option<&Expr>,
        value: &Expr,
        body: &[Statement],
        frame: &Rc<Frame>,
        at: &At,
    ) -> Result<()> {
        let source = self.expression(array, frame)?;
        let known = self.known_items(&source, frame, at)?;
        if let Some(class) = element.class.as_deref().filter(|class| self.project.is_own(class)) {
            self.assume(format!(
                "The tool takes each element of the array in {} as an object of the class {class}, because the doc comment of the property gives this class. This needs a data converter of the project, because the JSON converter of the SDK gives an array.",
                place(at)
            ));
        }
        let rounds = self.new_rounds(frame);
        self.store(&rounds.count, "0", at)?;
        self.store(&rounds.asked, tla::boolean(false), at)?;
        let (head, inner, next, end) = (self.next(frame, at), self.next(frame, at), self.next(frame, at), self.next(frame, at));
        self.jump(&head, &head, at)?;
        let outer = (std::mem::replace(&mut self.looping, true), self.rounds.replace(rounds.clone()));
        let normal = known.as_ref().map(|(items, index)| format!("KnownHasItem({}, {})", self.load(items), self.load(index)));
        let question = Question { text: format!("{} has one more element", self.source_text(array)), parts: vec![array], normal, lasts: false };
        let condition = self.guess(&question, frame, at);
        (self.looping, self.rounds) = outer;
        self.branch(&condition?, &inner, &end, &inner, at)?;
        self.count_rounds(None, &rounds, MOST_ROUNDS, frame, at)?;
        let item = |compiler: &Self, field: &str| match &known {
            Some((items, index)) => format!("KnownItem({}, {}).{field}", compiler.load(items), compiler.load(index)),
            None => OPAQUE.into(),
        };
        self.assign(value, item(self, "value"), element, frame)?;
        if let Some(key) = key {
            self.assign(key, item(self, "key"), &Type::opaque("mixed"), frame)?;
        }
        self.looped(body, &end, &next, frame)?;
        self.jump(&next, &next, at)?;
        if let Some((items, index)) = &known {
            self.store(index, &format!("KnownNext({}, {})", self.load(items), self.load(index)), at)?;
        }
        self.bound_loop(", because the model does not know the array", at);
        self.jump(&head, &end, at)?;

        known.map_or(Ok(()), |(items, index)| {
            self.store(&items, NULL, at)?;
            self.store(&index, NULL, at)
        })
    }

    pub(super) fn new_rounds(&mut self, frame: &Frame) -> Rounds {
        let rounds = Rounds { count: self.slot(frame, "loop rounds"), asked: self.slot(frame, "loop asked") };
        self.counters.push((tla::identifier(&rounds.count.slot), "0"));
        self.counters.push((tla::identifier(&rounds.asked.slot), tla::boolean(false)));

        rounds
    }

    fn iterate_list(&mut self, (array, kind): (&str, &Type), key: Option<&Expr>, value: &Expr, body: &[Statement], frame: &Rc<Frame>, at: &At) -> Result<()> {
        let (items, index) = (self.slot(frame, "items"), self.slot(frame, "index"));
        self.store(&items, array, at)?;
        self.store(&index, "1", at)?;

        let (head, inner, next, end) = (self.next(frame, at), self.next(frame, at), self.next(frame, at), self.next(frame, at));
        self.jump(&head, &head, at)?;
        let condition = format!("{} <= Len({})", self.load(&index), self.load(&items));
        self.branch(&condition, &inner, &end, &inner, at)?;
        self.loops += 1;
        let entry = format!("{}[{}]", self.load(&items), self.load(&index));
        self.assign(value, format!("{entry}.value"), &kind.element_or_mixed(), frame)?;
        if let Some(key) = key {
            let entry = format!("{}[{}]", self.load(&items), self.load(&index));
            self.assign(key, format!("{entry}.key"), &Kind::Mixed.into(), frame)?;
        }
        self.looped(body, &end, &next, frame)?;
        self.loops -= 1;
        self.jump(&next, &next, at)?;
        let following = format!("{} + 1", self.load(&index));
        self.store(&index, &following, at)?;
        self.jump(&head, &end, at)?;
        self.store(&items, NULL, at)?;

        self.store(&index, NULL, at)
    }
}

fn more_rounds(at: &At) -> String {
    format!("more than {MOST_ROUNDS} rounds of the loop in {}", place(at))
}

pub(super) fn suspends_each_round(body: &[Statement]) -> bool {
    let mut spins = false;

    suspends_or_leaves(body, &mut spins) && !spins
}

fn suspends_or_leaves(body: &[Statement], spins: &mut bool) -> bool {
    for statement in body {
        let is_done = match &statement.kind {
            StatementKind::Expression(Expr { node: Node::Assign(_, value), .. }) => is_yield(value),
            StatementKind::Expression(expression) => is_yield(expression),
            StatementKind::Return(_) | StatementKind::Break(_) => true,
            StatementKind::Continue(_) => {
                *spins = true;
                true
            }
            StatementKind::Block(inner) => suspends_or_leaves(inner, spins),
            StatementKind::If { clauses, otherwise } => {
                let ends: Vec<bool> = clauses.iter().map(|(_, inner)| inner).chain([otherwise]).map(|inner| suspends_or_leaves(inner, spins)).collect();
                !ends.contains(&false)
            }
            _ => {
                statement.walk(&mut |inner| *spins |= matches!(inner.kind, StatementKind::Continue(_)));
                false
            }
        };
        if is_done {
            return true;
        }
    }

    false
}

fn is_yield(expression: &Expr) -> bool {
    matches!(expression.node, Node::Yield(_) | Node::YieldFrom(_))
}
