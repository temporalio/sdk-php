use super::interpret::{Interpreter, Run, Stop};
use super::value::{ABSENT, Real};
use twa_ir::graph::{Constant, Key, Meaning, Row, Site};

const NESTING: usize = 64;

impl Interpreter<'_> {
    fn peek(&self, value: &Real) -> Run<Real> {
        let item = match value {
            Real::Object(id) => self.things[*id].fields.get(&Key::text("x")),
            Real::Array(items, _) => items.values().next(),
            _ => None,
        };
        let value = self.dereference(item.cloned().unwrap_or(ABSENT))?;

        Ok(if matches!(value, Real::Constant(_)) && !value.is_mark() { value } else { ABSENT })
    }

    fn is_same(&self, first: &Real, second: &Real, nesting: usize) -> Run<bool> {
        if nesting == 0 {
            return Err(Stop::End);
        }
        let (first, second) = (self.dereference(first.clone())?, self.dereference(second.clone())?);
        let (Real::Array(first, _), Real::Array(second, _)) = (&first, &second) else { return Ok(first == second) };
        if !first.keys().eq(second.keys()) {
            return Ok(false);
        }
        for (first, second) in first.values().zip(second.values()) {
            if !self.is_same(first, second, nesting - 1)? {
                return Ok(false);
            }
        }

        Ok(true)
    }

    pub fn compute(&mut self, row: &Row, operands: Vec<Real>, site: Site) -> Run<Real> {
        let is_refused = row.meaning == Meaning::Copy && row.can_throw && operands[0] == ABSENT;
        if is_refused && (&*row.name == "strict" || self.numbers.is_one_of(2)) {
            return Err(self.error());
        }
        let constants: Option<Vec<Constant>> = operands
            .iter()
            .map(|value| match value {
                Real::Constant(constant) => Some(constant.clone()),
                _ => None,
            })
            .collect();
        let folded = row.fold.zip(constants).and_then(|(fold, constants)| fold(&constants)).map(Real::Constant);
        let key = |value: &Real| match value {
            Real::Constant(Constant::Int(number)) => Key::Int(*number),
            Real::Constant(Constant::Text(text)) => Key::Text(text.clone()),
            _ => Key::text("?"),
        };
        Ok(match (row.meaning, operands.as_slice()) {
            (_, _) if folded.is_some() => folded.unwrap(),
            (Meaning::Copy, [value]) => value.clone(),
            (Meaning::Same, [first, second]) => Real::bool(self.is_same(first, second, NESTING)?),
            (Meaning::NotSame, [first, second]) => Real::bool(!self.is_same(first, second, NESTING)?),
            (Meaning::Less, _) => Real::bool(false),
            (Meaning::Not, [value]) => Real::bool(*value == Real::bool(false)),
            (Meaning::Truth, _) => Real::bool(true),
            (Meaning::List, values) => Real::Array((0..).map(Key::Int).zip(values.iter().cloned()).collect(), i64::try_from(values.len()).unwrap()),
            (Meaning::Map, values) => {
                let items: Vec<_> = values.as_chunks::<2>().0.iter().map(|pair| (key(&pair[0]), pair[1].clone())).collect();
                let next = items.iter().filter_map(|(key, _)| if let Key::Int(number) = key { Some(number + 1) } else { None }).max().unwrap_or(0).max(0);

                Real::Array(items.into_iter().collect(), next)
            }
            (Meaning::Item, [Real::Object(_) | Real::Coroutine(_), _]) => self.any(),
            (Meaning::Item, [container, item]) => {
                let item = self.index(container, &key(item))?;

                self.dereference(item)?
            }
            (Meaning::ElementOf, [value, list]) => Real::bool(matches!(list, Real::Array(items, _) if items.values().any(|item| item == value))),
            _ => match &*row.name {
                "is_set" => Real::bool(true),
                "is_int" => Real::bool(false),
                "peek" => self.peek(&operands[0])?,
                "add" => Real::Constant(Constant::Null),
                "random" => Real::Constant(Constant::Int(i64::try_from(self.numbers.below(5)).unwrap())),
                "activity" => Real::Object(self.thing(Some(site), "Promise")),
                "each" => self.each(&operands)?,
                "unknown" => self.unknown(operands)?,
                name => panic!("no row {name}"),
            },
        })
    }
}
