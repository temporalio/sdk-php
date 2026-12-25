use super::access::{Action, Asked};
use super::magic::{Change, Through};
use super::{Bind, Steps};
use crate::declaration::Type;
use crate::index::class::Property;
use crate::language::{Mode, Operator, Types};
use crate::late::{Base, Instruction, LatePlace, Place};
use std::rc::Rc;
use twa_ir::graph::{self, Constant, Link, Nothing, Operand, Reach, Row};
use twa_ir::value::Content;

const KIND: &str = "Access";
const RUNS_CODE: &str = "Call";

pub(super) struct Refused {
    kind: &'static str,
    reason: String,
    reach: Reach<Nothing>,
}

pub(super) struct Reached {
    pub place: graph::Place<Nothing>,
    pub hints: Vec<Option<Type>>,
    pub through: Option<Through>,
    is_absent: bool,
}

impl Reached {
    pub fn load(self, row: &Rc<Row>, steps: &mut Steps<'_>) -> Operand {
        let mode = Mode::of(row);
        if self.is_absent && !mode.is_some_and(|mode| Action::Read(mode).is_quiet()) {
            let value = steps.emit(graph::Instruction::Load(self.place, Mode::Property.row()));

            return if mode == Some(Mode::Value) { value } else { steps.emit(graph::Instruction::Load(graph::Place::value(value), row.clone())) };
        }

        let is_new = matches!(self.place.links.last(), Some(Link::Index(_) | Link::Field(_))) && steps.facts.place(&self.place).content.has(&Constant::Absent);
        let value = steps.emit(graph::Instruction::Load(self.place.clone(), row.clone()));
        if is_new && matches!(mode, Some(Mode::Update | Mode::Step)) {
            steps.run(graph::Instruction::Store(self.place, value.clone()));
        }

        value
    }
}

impl Refused {
    pub fn names(reason: impl Into<String>) -> Self {
        Self { kind: KIND, reason: reason.into(), reach: Reach::Frame }
    }

    pub fn place(reason: impl Into<String>) -> Self {
        Self { kind: KIND, reason: reason.into(), reach: Reach::Values(vec![]) }
    }

    fn with_kind(self, runs_code: bool) -> Self {
        Self { kind: if runs_code { RUNS_CODE } else { self.kind }, ..self }
    }

    fn add(&mut self, value: Operand) {
        if let Reach::Values(values) = &mut self.reach {
            values.push(value);
        }
    }

    pub fn unknown(self, steps: &mut Steps<'_>) -> Operand {
        steps.unknown(self.kind, self.reason, self.reach)
    }
}

impl Bind<'_> {
    pub(super) fn access(&self, instruction: &Instruction, is_first: bool, steps: &mut Steps<'_>) -> Operand {
        match instruction {
            Instruction::Load(place, row) => match self.reach(place, Action::Read(Mode::of(row).unwrap_or(Mode::Raw)), is_first, steps) {
                Ok(Reached { through: Some(through), .. }) => self.read_through(through, row, steps),
                Ok(reached) => reached.load(row, steps),
                Err(refused) => {
                    let value = refused.unknown(steps);

                    if row.can_throw { steps.compute(row.clone(), vec![value]) } else { value }
                }
            },
            Instruction::Store(place, value) => self.write(place, value, is_first, steps),
            Instruction::Refer(place) => self.changed(place, Action::Refer, None, steps, graph::Instruction::Refer),
            Instruction::Bind(place, cell) => self.changed(place, Action::Refer, Some(cell), steps, |place| graph::Instruction::Bind(place, cell.clone())),
            Instruction::Unset(place) => self.changed(place, Action::Remove, None, steps, graph::Instruction::Unset),
            Instruction::Compute(..) | Instruction::New(_) | Instruction::Call(..) | Instruction::Unknown { .. } | Instruction::Late(_) => {
                steps.unknown(KIND, "a step without a place", Reach::Frame)
            }
        }
    }

    pub(super) fn write(&self, place: &Place, value: &Operand, is_first: bool, steps: &mut Steps<'_>) -> Operand {
        match self.reach(place, Action::Write, is_first, steps) {
            Ok(Reached { through: Some(through), .. }) => {
                self.change_through(through, Change::Store(value.clone()), steps);

                value.clone()
            }
            Ok(reached) => match self.accepted(value, &reached.hints, steps) {
                Some(value) => steps.emit(graph::Instruction::Store(reached.place, value)),
                None => {
                    steps.unknown(KIND, "a value for properties of different types", Reach::Frame);

                    value.clone()
                }
            },
            Err(mut refused) => {
                refused.add(value.clone());
                refused.unknown(steps);

                value.clone()
            }
        }
    }

    fn changed(
        &self,
        place: &Place,
        action: Action,
        given: Option<&Operand>,
        steps: &mut Steps<'_>,
        make: impl FnOnce(graph::Place<Nothing>) -> graph::Instruction<Nothing>,
    ) -> Operand {
        match self.reach(place, action, false, steps) {
            Ok(Reached { through: Some(through), .. }) => {
                self.change_through(through, Change::Unset, steps);

                Operand::NULL
            }
            Ok(reached) => steps.emit(make(reached.place)),
            Err(mut refused) => {
                given.into_iter().for_each(|given| refused.add(given.clone()));

                refused.unknown(steps)
            }
        }
    }

    pub(super) fn reach(&self, place: &Place, action: Action, is_first: bool, steps: &mut Steps<'_>) -> Result<Reached, Refused> {
        let base = &place.base;
        let mut place = self.place(place, steps)?;
        let here = self.here(steps);
        let is_loud = action.is_read() && !action.is_quiet();
        let mut hints = vec![];
        let mut is_absent = false;
        let mut known = None;
        if let Base::Late(LatePlace::ClassField { class, name }) = base {
            let property = self.static_property(class, name, steps).map_err(Refused::place)?;
            let base = graph::Place { base: place.base.clone(), links: vec![] };
            let is_last = place.links.is_empty();
            let action = action.at(place.links.first());
            let now = steps.facts.place(&base).content;
            self.check_write(&property, &Asked { name: &property.name, action, is_first: false, now: &now, here: &here }).map_err(Refused::place)?;
            hints = vec![property.hint.as_ref().map(|hint| property.scope.hint(hint))];
            is_absent = can_be_absent(&now, &hints);
            if is_absent && is_loud && !is_last {
                let value = steps.emit(graph::Instruction::Load(base, Mode::Property.row()));
                known = Some((value, 0));
            }
        }
        if here.signature.is_none() {
            return Ok(Reached { place: after(&place, known.as_ref()), hints, through: None, is_absent });
        }
        let last = place.links.len();
        for position in 0..last {
            let is_last = position + 1 == last;
            let owner = graph::Place { base: place.base.clone(), links: place.links[..position].to_vec() };
            let content = steps.facts.place(&owner).content;
            let action = action.at(place.links.get(position + 1));
            is_absent = false;
            if !matches!(place.links[position], Link::Field(_)) {
                let owned = after(&owner, known.as_ref());
                if let Some(through) = self.item_through(&content, &place.links[position..], action, &owned, steps) {
                    return Ok(Reached { place: owned, hints: vec![], through: Some(through), is_absent: false });
                }
            }
            match &place.links[position] {
                Link::Field(name) => {
                    let field = owner.clone().with(Link::Field(name.clone()));
                    let Some(known_name) = steps.text(name) else {
                        let mut refused = of_owner("a property with a name that is not known".into(), &owner, steps);
                        refused.add(name.clone());

                        return Err(refused);
                    };
                    let now = steps.facts.place(&field).content;
                    let owned = after(&owner, known.as_ref());
                    if let Some(through) = self.field_through((&content, &now, &known_name), &place.links[position..], action, &here, (&owned, steps)) {
                        return Ok(Reached { place: owned, hints: vec![], through: Some(through), is_absent: false });
                    }
                    let found = self.properties(&content, &Asked { name: &known_name, action, is_first, now: &now, here: &here });
                    let found = found.map_err(|reason| of_owner(reason, &owner, steps).with_kind(self.runs_code(&content, &place.links[position], steps)))?;
                    let hint = |property: &Rc<Property>| Some(property.scope.hint(property.hint.as_ref()?));
                    hints = found.iter().map(|property| property.as_ref().and_then(hint)).collect();
                    is_absent = can_be_absent(&now, &hints);
                    if is_absent && is_loud && !is_last {
                        let value = steps.emit(graph::Instruction::Load(after(&field, known.as_ref()), Mode::Property.row()));
                        known = Some((value, position + 1));
                    }
                }
                Link::Index(key) => {
                    self.item(&content, &owner, action, steps)?;
                    if self.is_offset(key, &content, action, steps) {
                        if action.is_read() && steps.content(key).has(&Constant::Absent) {
                            let mode = if is_loud { Mode::Value } else { Mode::Quiet };
                            let value = steps.emit(graph::Instruction::Load(after(&owner, known.as_ref()), mode.row()));
                            known = Some((value, position));
                        }
                        let key = self.offset(key, &content, &owner, action, steps)?;
                        place.links[position] = Link::Index(key);
                    }
                    hints.clear();
                }
                Link::Append => {
                    self.item(&content, &owner, action, steps)?;
                    hints.clear();
                }
            }
        }

        Ok(Reached { place: after(&place, known.as_ref()), hints, through: None, is_absent })
    }

    fn is_offset(&self, key: &Operand, container: &Content, action: Action, steps: &Steps<'_>) -> bool {
        let (types, container) = (Types::of(&steps.content(key)), Types::of(container));
        let is_wrong = types.has(Types::ARRAY | Types::ANY_OBJECT) && (!action.is_read() || container.has(Types::ARRAY | Types::TEXT));

        is_wrong && !container.has(Types::ANY_OBJECT) || container.has(Types::TEXT) && !action.is_quiet() && !types.is_only(Types::INT)
    }

    fn offset(&self, key: &Operand, content: &Content, owner: &graph::Place<Nothing>, action: Action, steps: &mut Steps<'_>) -> Result<Operand, Refused> {
        let (container, empty) = (Types::of(content), Types::NOTHING | Types::FALSE);
        let is_wrong = Types::of(&steps.content(key)).has(Types::ARRAY | Types::ANY_OBJECT);
        if is_wrong && matches!(action, Action::Write | Action::Refer) && container.has(empty) {
            if !container.is_only(empty) {
                return Err(of_owner("a wrong key for a value that can be no array".into(), owner, steps));
            }
            let array = steps.operator(Operator::Array, vec![]);
            steps.run(graph::Instruction::Store(owner.clone(), array));
        }

        Ok(steps.operator(Operator::Offset, vec![key.clone()]))
    }

    fn item(&self, content: &Content, owner: &graph::Place<Nothing>, action: Action, steps: &mut Steps<'_>) -> Result<(), Refused> {
        if !Types::of(content).has(Types::ANY_OBJECT) {
            return Ok(());
        }
        let runs_code = self.runs_code(content, &Link::Append, steps);
        let refused = of_owner("an item of a value that can be an object".into(), owner, steps).with_kind(runs_code);
        if action.is_read() {
            return Err(refused);
        }
        refused.unknown(steps);

        Ok(())
    }

    fn accepted(&self, value: &Operand, hints: &[Option<Type>], steps: &mut Steps<'_>) -> Option<Operand> {
        let is_strict = self.here(steps).is_strict();
        match hints {
            [] => Some(value.clone()),
            [first, others @ ..] if others.iter().all(|hint| hint == first) => {
                Some(first.as_ref().map_or_else(|| value.clone(), |hint| self.typed(value, hint, is_strict, steps)))
            }
            hints => {
                let content = steps.content(value);

                hints.iter().flatten().all(|hint| self.fitted(&content, hint, is_strict).is_same()).then(|| value.clone())
            }
        }
    }
}

fn after(place: &graph::Place<Nothing>, known: Option<&(Operand, usize)>) -> graph::Place<Nothing> {
    known.map_or_else(|| place.clone(), |(value, first)| graph::Place { base: graph::Base::Value(value.clone()), links: place.links[*first..].to_vec() })
}

fn can_be_absent(now: &Content, hints: &[Option<Type>]) -> bool {
    now.has(&Constant::Absent) && hints.iter().any(Option::is_some)
}

fn of_owner(reason: String, owner: &graph::Place<Nothing>, steps: &mut Steps<'_>) -> Refused {
    let value = match owner {
        graph::Place { base: graph::Base::Slot(slot), links } if links.is_empty() => Operand::Slot(*slot),
        graph::Place { base: graph::Base::Value(value), links } if links.is_empty() => value.clone(),
        place => steps.emit(graph::Instruction::Load(place.clone(), Mode::Quiet.row())),
    };

    Refused { kind: KIND, reason, reach: Reach::Values(vec![value]) }
}
