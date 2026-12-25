use super::access::Action;
use super::here::Here;
use super::member::Member;
use super::routine::Draft;
use super::{Bind, Made, Steps};
use crate::language::{Mode, Operator, Types};
use crate::late::{self, Called, Callee, Late};
use std::rc::Rc;
use twa_ir::graph::{Argument, BlockId, Constant, End, Instruction, Link, Name, Nothing, Operand, Parameter, Passing, Place, Row, Slot};
use twa_ir::value::{Content, Kinds};

const OWNER: Slot = 0;
const KEY: Slot = 1;
const LATER: Slot = 2;
const KEPT: &str = "kept";

#[derive(Debug)]
pub(super) struct Magic {
    reads: &'static str,
    writes: &'static str,
    tests: &'static str,
    removes: &'static str,
}

pub(super) const ITEMS: Magic = Magic { reads: "offsetGet", writes: "offsetSet", tests: "offsetExists", removes: "offsetUnset" };
pub(super) const FIELDS: Magic = Magic { reads: "__get", writes: "__set", tests: "__isset", removes: "__unset" };

pub(super) struct Through {
    magic: &'static Magic,
    owner: Operand,
    key: Operand,
    later: Vec<Link>,
    runs: Runs,
}

#[derive(Clone, Copy, Debug)]
struct Runs {
    has_read: bool,
    has_test: bool,
}

pub(super) enum Change {
    Store(Operand),
    Unset,
}

impl Magic {
    fn names(&self) -> [&'static str; 4] {
        [self.reads, self.writes, self.tests, self.removes]
    }

    fn method(&self, action: Action) -> Option<&'static str> {
        match action {
            Action::Refer | Action::Read(Mode::Raw | Mode::Exists) => None,
            Action::Read(_) | Action::Enter | Action::Open | Action::Clear => Some(self.reads),
            Action::Write => Some(self.writes),
            Action::Remove => Some(self.removes),
        }
    }
}

impl Bind<'_> {
    pub(super) fn item_through(&self, content: &Content, links: &[Link], action: Action, owner: &Place<Nothing>, steps: &mut Steps<'_>) -> Option<Through> {
        let runs = self.runs(content, &ITEMS, action)?;
        let key = match &links[0] {
            Link::Index(key) => key.clone(),
            Link::Append => Operand::NULL,
            Link::Field(_) => return None,
        };

        Some(Through { magic: &ITEMS, owner: whole(owner, steps), key, later: links[1..].to_vec(), runs })
    }

    pub(super) fn field_through(
        &self,
        (content, now, name): (&Content, &Content, &Name),
        links: &[Link],
        action: Action,
        here: &Here,
        (owner, steps): (&Place<Nothing>, &mut Steps<'_>),
    ) -> Option<Through> {
        let method = FIELDS.method(action)?;
        let runs = self.runs(content, &FIELDS, action)?;
        let can_be_absent = now.is_nothing() || now.has(&Constant::Absent);
        let is_missing = |class: &Name| {
            let Ok(class) = self.index.class(class) else { return false };
            let is_inside = class.method(method).ok().flatten().is_some_and(|method| here.routine == Some(method.function));
            match self.member(&class, name, here) {
                Member::Own(_) => false,
                Member::Hidden => !is_inside,
                Member::Missing => !is_inside && can_be_absent && class.instance_property(name).is_none(),
            }
        };
        if !self.possible_classes(content).iter().all(is_missing) {
            return None;
        }

        Some(Through { magic: &FIELDS, owner: whole(owner, steps), key: Operand::text(&**name), later: links[1..].to_vec(), runs })
    }

    fn runs(&self, content: &Content, magic: &Magic, action: Action) -> Option<Runs> {
        let is_known = !content.kinds().has(Kinds::OBJECT | Kinds::FUNCTION) && Types::of(content).is_only(Types::OBJECT);
        let classes = self.possible_classes(content);
        let has = |method| {
            let count = classes.iter().filter(|class| self.hidden_method(class, method).is_some()).count();

            (count == 0 || count == classes.len()).then_some(count > 0)
        };
        let runs = Runs { has_read: has(magic.reads)?, has_test: has(magic.tests)? };
        let is_run = has(magic.method(action)?)? || action.is_quiet() && runs.has_test;

        (is_known && is_run).then_some(runs)
    }

    pub(super) fn runs_code(&self, content: &Content, link: &Link, steps: &Steps<'_>) -> bool {
        let magic = if matches!(link, Link::Field(_)) { &FIELDS } else { &ITEMS };
        let name = if let Link::Field(name) = link { steps.text(name) } else { None };
        let has_hook = |class: &Name| {
            let Ok(class) = self.index.class(class) else { return false };
            let property = name.as_ref().and_then(|name| class.instance_property(name));

            property.is_some_and(|property| property.get.is_some() || property.set.is_some())
        };
        let has_magic = |class: &Name| magic.names().iter().any(|method| self.hidden_method(class, method).is_some());

        self.possible_classes(content).iter().any(|class| has_magic(class) || has_hook(class))
    }

    pub(super) fn read_through(&self, through: Through, row: &Rc<Row>, steps: &mut Steps<'_>) -> Operand {
        let mode = Mode::of(row).unwrap_or(Mode::Raw);
        let is_last = through.later.is_empty();
        let is_quiet = Action::Read(mode).is_quiet();
        let mut draft = Draft::default();
        let first = draft.block();
        if is_last && mode == Mode::IsSet {
            let answer =
                if through.runs.has_test { through.ask(&mut draft, first, through.magic.tests, vec![]) } else { Operand::Constant(Constant::Bool(false)) };
            let answer = draft.compute(first, Operator::ToBool, vec![answer]);
            draft.end(first, End::Return(answer));

            return self.enter(through, "isset", draft, vec![], steps);
        }
        let mut found = first;
        if is_quiet && through.runs.has_test {
            let (there, absent) = (draft.block(), draft.block());
            let answer = through.ask(&mut draft, first, through.magic.tests, vec![]);
            let answer = draft.compute(first, Operator::ToBool, vec![answer]);
            draft.end(first, End::Branch { condition: answer, then: there, otherwise: absent });
            let value = draft.emit(absent, late::Instruction::Load(Place::value(Operand::NULL), row.clone()));
            draft.end(absent, End::Return(value));
            found = there;
        }
        let is_absent = !through.runs.has_read || is_last && mode == Mode::IsEmpty && !through.runs.has_test;
        let value = if is_absent { Operand::NULL } else { through.ask(&mut draft, found, through.magic.reads, vec![]) };
        let value = draft.emit(found, late::Instruction::Load(through.place(value), row.clone()));
        draft.end(found, End::Return(value));

        self.enter(through, &format!("read {mode:?}"), draft, vec![], steps)
    }

    pub(super) fn change_through(&self, through: Through, change: Change, steps: &mut Steps<'_>) {
        let mut draft = Draft::default();
        let first = draft.block();
        let last = LATER + through.keys().len();
        match (&change, through.later.is_empty()) {
            (Change::Store(_), true) => {
                through.ask(&mut draft, first, through.magic.writes, vec![Operand::Slot(last)]);
            }
            (Change::Unset, true) => {
                through.ask(&mut draft, first, through.magic.removes, vec![]);
            }
            (Change::Store(_), false) => {
                let value = through.ask(&mut draft, first, through.magic.reads, vec![]);
                draft.run(first, late::Instruction::Store(through.place(value), Operand::Slot(last)));
            }
            (Change::Unset, false) => {
                let value = through.ask(&mut draft, first, through.magic.reads, vec![]);
                draft.run(first, late::Instruction::Unset(through.place(value)));
            }
        }
        draft.end(first, End::Return(Operand::NULL));
        let (name, given) = match change {
            Change::Store(value) => ("store", vec![value]),
            Change::Unset => ("unset", vec![]),
        };
        self.enter(through, name, draft, given, steps);
    }

    fn enter(&self, through: Through, name: &str, draft: Draft, given: Vec<Operand>, steps: &mut Steps<'_>) -> Operand {
        let kinds: String = through.later.iter().map(|link| if matches!(link, Link::Field(_)) { "->" } else { "[]" }).collect();
        let function = steps.facts.function();
        let key = format!("{} {name} {kinds} {:?} {}", through.magic.reads, through.runs, function.0).into();
        let operands: Vec<_> = [through.owner.clone(), through.key.clone()].into_iter().chain(through.keys()).chain(given).collect();
        let slots = vec![KEPT; operands.len()];
        let parameters = (0..operands.len()).map(|slot| Parameter { slot, passing: Passing::Value, is_variadic: false, default: None }).collect();
        let routine = self.add(Made::Within { key, function, routine: Rc::new(draft.routine(through.magic.reads, &slots, parameters)) });

        steps.emit(Instruction::Call(Operand::Function(routine), operands.into_iter().map(Argument::Value).collect()))
    }
}

impl Through {
    fn keys(&self) -> Vec<Operand> {
        self.later.iter().map(|link| if let Link::Index(key) | Link::Field(key) = link { key.clone() } else { Operand::NULL }).collect()
    }

    fn place(&self, value: Operand) -> late::Place {
        let slots = (LATER..).map(Operand::Slot).zip(&self.later);
        let links = slots.map(|(slot, link)| match link {
            Link::Index(_) => Link::Index(slot),
            Link::Field(_) => Link::Field(slot),
            Link::Append => Link::Append,
        });

        late::Place { links: links.collect(), ..Place::value(value) }
    }

    fn ask(&self, draft: &mut Draft, block: BlockId, method: &str, given: Vec<Operand>) -> Operand {
        let callee = Callee::Method { receiver: Operand::Slot(OWNER), name: Operand::text(method) };
        let arguments = [Operand::Slot(KEY)].into_iter().chain(given).map(Argument::Value).collect();

        draft.emit(block, Late::Call(Box::new(Called { callee, arguments, places: vec![], fixed: vec![], is_weak: false })).into())
    }
}

fn whole(place: &Place<Nothing>, steps: &mut Steps<'_>) -> Operand {
    match place {
        Place { base: twa_ir::graph::Base::Slot(slot), links } if links.is_empty() => Operand::Slot(*slot),
        Place { base: twa_ir::graph::Base::Value(value), links } if links.is_empty() => value.clone(),
        place => steps.emit(Instruction::Load(place.clone(), Mode::Quiet.row())),
    }
}
