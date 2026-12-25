use super::decide::{World, unknown};
use super::outcome::{Outcome, Verdict};
use super::trace::Trace;
use super::value::{at, parsed};
use crate::checks::Check;
use crate::search::{Answer, Reason, Way};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Result;
use std::iter::repeat_n;

const A_LOOP: &str = "The run stays in a loop. The loop can end when";
const EACH_LOOP: &str = "Each loop of the workflow ends";

#[derive(Default)]
pub struct Loops(BTreeMap<Way, Vec<Value>>);

impl Loops {
    pub fn answer(&mut self, world: &World, check: &Check) -> Result<Answer> {
        loop {
            let answer = world.answer_with_ways(check, self.0.keys())?;
            let Answer::Found(report) = &answer else { return Ok(answer) };
            let known = self.0.len();
            for (way, seen) in seen(&Trace::of(report)) {
                if !left(world, &way, &seen).is_empty() {
                    self.0.entry(way).or_insert(seen);
                }
            }
            if self.0.len() == known {
                return Ok(answer);
            }
        }
    }

    pub fn open(&self, world: &World, check: &str, reason: &Reason) -> Outcome {
        if self.0.is_empty() {
            return Outcome::new(check, Verdict::Undetermined, vec![unknown(reason)]);
        }
        let found = format!("{A_LOOP} {}.", self.ways(world));

        Outcome::new(check, Verdict::Possible, vec![found, unknown(reason)])
    }

    pub fn reason(&self, world: &World) -> Vec<String> {
        if self.0.is_empty() { vec![] } else { vec![format!("{EACH_LOOP}, because {} at some time.", self.ways(world))] }
    }

    fn ways(&self, world: &World) -> String {
        let ways: Vec<_> = self.0.iter().map(|(way, seen)| text(way, seen, &left(world, way, seen))).collect();

        ways.join(" and ")
    }
}

fn seen(trace: &Trace) -> BTreeMap<Way, Vec<Value>> {
    let mut seen = BTreeMap::<_, Vec<_>>::new();
    for event in trace.cycle().iter().flat_map(|step| &step.events) {
        let text = |field: &str| event[field].as_str().unwrap_or_default().to_string();
        match event["event"].as_str() {
            Some("reply") => {
                let value = (event["ok"] == true).then(|| at(&event["value"], &event["id"]).clone());
                seen.entry(Way::Answer(text("name"))).or_default().extend(value);
            }
            Some("choice") => seen.entry(Way::Choice(text("place"))).or_default().push(event["answer"].clone()),
            _ => {}
        }
    }

    seen
}

fn left(world: &World, way: &Way, seen: &[Value]) -> Vec<Value> {
    let Way::Answer(name) = way else {
        return [json!(false), json!(true)].into_iter().filter(|answer| !seen.contains(answer)).collect();
    };
    let results = world.model.facts.results.get(name).into_iter().flatten();
    let (plain, others): (Vec<_>, Vec<_>) = results.partition(|result| has_plain_text(result));
    let seen_others: BTreeSet<_> = seen.iter().filter(|value| !is_plain(value)).map(Value::to_string).collect();
    let others = others.len().saturating_sub(seen_others.len());

    plain.into_iter().map(|value| parsed(value)).filter(|value| !seen.contains(value)).chain(repeat_n(Value::Null, others)).collect()
}

fn has_plain_text(result: &str) -> bool {
    ["TRUE", "FALSE"].contains(&result) || result.starts_with('"') || result.parse::<i64>().is_ok()
}

fn is_plain(value: &Value) -> bool {
    value.is_boolean() || value.is_number() || value.is_string()
}

fn text(way: &Way, seen: &[Value], left: &[Value]) -> String {
    match (way, left) {
        (Way::Choice(place), _) => format!("the unknown condition at {place} is {}", left[0]),
        (Way::Answer(name), _) if seen.is_empty() => format!("{name} gives a result"),
        (Way::Answer(name), [value]) if is_plain(value) => format!("{name} returns {value}"),
        (Way::Answer(name), _) => format!("{name} gives another result"),
    }
}
