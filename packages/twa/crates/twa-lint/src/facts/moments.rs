use super::{Facts, Way, construct};
use std::collections::BTreeMap;
use twa_ir::effect::{Effect, Outcome, Writes};
use twa_ir::engine::ContextId;
use twa_ir::graph::{Instruction, Meaning, Nothing, Row, Site, Step};
use twa_ir::questions::{At, Node, Touch};
use twa_ir::values::{Observer, Spot, View};
use twa_php::language::{DateUse, can_be_a_date, gives_a_moment, is_a_mutable_date};

const OPEN_FORMAT: &str = "a format that is not known";
const OTHER_DATE: &str = "a date with a time zone that is not known";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Zoned {
    #[default]
    Value,
    Moment,
    MutableMoment,
    LocalText,
}

#[derive(Clone, Copy, Debug)]
struct Used {
    by: Option<DateUse>,
    is_mutable: bool,
}

#[derive(Default)]
pub(super) struct Dates(BTreeMap<(ContextId, Site), Used>);

impl Zoned {
    pub fn of(row: &Row, effect: &Effect) -> Self {
        let is_date = effect.writes == Writes::First || matches!(&effect.result, Outcome::Value(content) if can_be_a_date(content));

        match is_date {
            true if gives_a_moment(row) => Self::Moment,
            true => Self::LocalText,
            false => Self::Value,
        }
    }
}

impl Facts<'_> {
    pub fn way_of_a_date(&self, date: Zoned, node: &Node, at: At<'_>, step: &Step<Nothing>, touch: Option<&Touch>) -> Way<Zoned> {
        let Instruction::Compute(row, operands) = &step.instruction else { return Way::On };
        let used = at.site().and_then(|site| self.answers.dates.0.get(&(at.context, site)));
        let is_replaced = used.is_some_and(|used| used.is_mutable && used.by == Some(DateUse::SetsZone));
        if date == Zoned::MutableMoment && is_replaced {
            return Way::Over;
        }
        let is_receiver = operands.first().is_some_and(|first| node.is_in(at.context, first));
        let by = used.filter(|_| is_receiver).and_then(|used| used.by);

        match (date, by) {
            (Zoned::Value, _) => Way::On,
            (Zoned::Moment | Zoned::MutableMoment, Some(DateUse::Clock | DateUse::Zone | DateUse::SetsClock)) => {
                Way::From(construct(&row.name), Zoned::Value, None)
            }
            (Zoned::Moment | Zoned::MutableMoment, Some(DateUse::Open)) => Way::From(construct(&row.name), Zoned::Value, Some(OPEN_FORMAT.into())),
            (Zoned::Moment | Zoned::MutableMoment, Some(DateUse::Moment | DateUse::SetsZone)) => Way::Lost,
            (Zoned::LocalText, Some(DateUse::Moment | DateUse::Zone | DateUse::SetsZone)) => Way::As(Zoned::Value, None),
            (Zoned::LocalText, Some(DateUse::Open)) => Way::As(Zoned::Value, Some(OPEN_FORMAT.into())),
            (Zoned::LocalText, Some(DateUse::Clock)) => Way::Lost,
            (Zoned::LocalText, None) if compares(row) => Way::As(Zoned::Value, Some(OTHER_DATE.into())),
            _ => kept(date, row, touch),
        }
    }
}

fn kept(date: Zoned, row: &Row, touch: Option<&Touch>) -> Way<Zoned> {
    let result = touch.and_then(|touch| touch.effect.as_ref()).map(|effect| match &effect.result {
        Outcome::Value(content) | Outcome::Later { value: content, .. } => content,
    });

    match result {
        Some(content) if date == Zoned::Moment && is_a_mutable_date(content) => Way::From(construct(&row.name), Zoned::MutableMoment, None),
        Some(content) if can_be_a_date(content) || content.array().is_some() => Way::On,
        None if !(compares(row) || matches!(row.meaning, Meaning::Not | Meaning::Truth)) => Way::On,
        _ => Way::Lost,
    }
}

fn compares(row: &Row) -> bool {
    matches!(row.meaning, Meaning::Same | Meaning::NotSame | Meaning::Equal | Meaning::NotEqual | Meaning::Less | Meaning::LessOrEqual)
}

impl Observer for Dates {
    fn step(&mut self, spot: Spot, step: &Step<Nothing>, view: &dyn View) {
        let Instruction::Compute(row, operands) = &step.instruction else { return };
        if row.meaning != Meaning::Other {
            return;
        }
        let contents: Vec<_> = operands.iter().map(|operand| view.value(operand).content).collect();
        let Some(date) = contents.first().filter(|first| can_be_a_date(first)) else { return };

        self.0.insert((spot.context, spot.site), Used { by: DateUse::of(row, &contents), is_mutable: is_a_mutable_date(date) });
    }
}
