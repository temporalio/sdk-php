use super::table::row;
use std::rc::Rc;
use twa_ir::graph::{Constant, Creation, Instruction, Link, Name, Operand, Place, Row};
use twa_ir::value::{Atom, Classes};
use twa_php::bind::{Bind, Steps};
use twa_php::language::{Mode, Operator};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Take {
    Parameter(usize),
    Field(usize, Vec<&'static str>),
    IsA(usize, &'static str),
    Result(usize),
    Constant(Constant),
    Row(&'static str, Vec<Take>),
    Hint(usize),
    FieldOfA(&'static str, usize, &'static str, Box<Take>),
}

pub(super) struct Taken<'t, 's, 'f> {
    pub bind: &'t Bind<'t>,
    pub given: &'t [Operand],
    pub steps: &'s mut Steps<'f>,
}

impl Taken<'_, '_, '_> {
    pub fn operand(&mut self, take: &Take) -> Operand {
        match take {
            Take::Parameter(position) => self.parameter(*position),
            Take::Constant(constant) => Operand::Constant(constant.clone()),
            Take::Field(position, path) => self.field(*position, path),
            Take::IsA(position, class) => self.is_a(*position, class),
            Take::Result(position) => {
                let callback = self.parameter(*position);

                self.steps.emit(Instruction::Call(callback, vec![]))
            }
            Take::Row(name, takes) => {
                let operands = takes.iter().map(|take| self.operand(take)).collect();

                self.compute(&row(name).expect("a row of the table"), operands)
            }
            Take::FieldOfA(class, position, field, other) => {
                if self.is_known_as(*position, class) {
                    self.field(*position, &[field])
                } else {
                    self.operand(other)
                }
            }
            Take::Hint(position) => self.hint(*position).map_or(Operand::NULL, |hint| Operand::text(&*hint)),
        }
    }

    pub fn compute(&mut self, row: &Rc<Row>, operands: Vec<Operand>) -> Operand {
        let constants: Option<Vec<_>> =
            operands.iter().map(|operand| if let Operand::Constant(constant) = operand { Some(constant.clone()) } else { None }).collect();
        let folded = constants.zip(row.fold).and_then(|(constants, fold)| fold(&constants));

        folded.map_or_else(|| self.steps.compute(row.clone(), operands), Operand::Constant)
    }

    pub fn object(&mut self, class: &str, fields: Vec<(Name, Operand)>) -> Operand {
        self.steps.emit(Instruction::New(Creation::Object { class: class.into(), fields }))
    }

    fn parameter(&self, position: usize) -> Operand {
        self.given.get(position).map_or(Operand::NULL, |operand| self.steps.known(operand))
    }

    fn field(&mut self, position: usize, path: &[&str]) -> Operand {
        let mut value = self.parameter(position);
        for name in path {
            if value == Operand::NULL {
                break;
            }
            value = self.one_field(&value, name);
        }

        value
    }

    fn one_field(&mut self, owner: &Operand, name: &str) -> Operand {
        if let Some(constant) = self.steps.field(owner, name) {
            return Operand::Constant(constant);
        }
        let place = Place::value(owner.clone()).with(Link::Field(Operand::text(name)));

        self.steps.emit(Instruction::Load(place, Mode::Quiet.row()))
    }

    fn is_known_as(&self, position: usize, class: &str) -> bool {
        let value = self.parameter(position);

        matches!(self.steps.content(&value).single(), Some(Atom::Object(_, own)) if self.bind.is_a(own, class))
    }

    fn is_a(&mut self, position: usize, class: &str) -> Operand {
        let value = self.parameter(position);
        match self.steps.content(&value).single() {
            Some(Atom::Object(_, own)) => Operand::bool(self.bind.is_a(own, class)),
            Some(Atom::Constant(_)) => Operand::bool(false),
            _ => self.steps.operator(Operator::InstanceOf, vec![value, Operand::text(class)]),
        }
    }

    fn hint(&self, position: usize) -> Option<Name> {
        let function = match self.steps.content(self.given.get(position)?).single()? {
            Atom::Function(function) | Atom::Closure(_, function) | Atom::Method(_, function) => *function,
            _ => return None,
        };

        Some(self.bind.parameter_hint(function, 0)?.to_string().into())
    }
}
