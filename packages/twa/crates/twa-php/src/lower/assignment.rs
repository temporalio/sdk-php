use super::Builder;
use super::form::{Form, form};
use super::place::has_null_safe;
use crate::language::{Mode, Operator};
use crate::late::{Base, Instruction, LatePlace, Place};
use mago_syntax::cst::{ArrayElement, Assignment, AssignmentOperator, Expression};
use twa_ir::graph::{Line, Link, Operand};

enum Source {
    Value(Operand),
    Place(Place),
}

impl Builder<'_, '_> {
    pub fn assignment(&mut self, assignment: &Assignment) -> Operand {
        let line = self.unit.line(assignment);
        let operator = match assignment.operator {
            AssignmentOperator::Assign(_) => return self.assign(assignment.lhs, assignment.rhs, line),
            AssignmentOperator::Coalesce(_) => return self.assign_coalesce(assignment.lhs, assignment.rhs, line),
            AssignmentOperator::Addition(_) => Operator::Add,
            AssignmentOperator::Subtraction(_) => Operator::Subtract,
            AssignmentOperator::Multiplication(_) => Operator::Multiply,
            AssignmentOperator::Division(_) => Operator::Divide,
            AssignmentOperator::Modulo(_) => Operator::Modulo,
            AssignmentOperator::Exponentiation(_) => Operator::Power,
            AssignmentOperator::Concat(_) => Operator::Concat,
            AssignmentOperator::BitwiseAnd(_) => Operator::And,
            AssignmentOperator::BitwiseOr(_) => Operator::Or,
            AssignmentOperator::BitwiseXor(_) => Operator::Xor,
            AssignmentOperator::LeftShift(_) => Operator::ShiftLeft,
            AssignmentOperator::RightShift(_) => Operator::ShiftRight,
        };
        let place = self.target(assignment.lhs);
        let right = self.expression(assignment.rhs);
        let fixed = self.fixed(&place, line);
        let old = self.load(place, Mode::Update, line);
        let value = self.compute(operator, vec![old, right], line);

        self.store(fixed, value, line)
    }

    pub fn fixed(&mut self, place: &Place, line: Line) -> Place {
        let mut fixed = |operand: &Operand| match operand {
            Operand::Slot(slot) => self.load(Place::slot(*slot), Mode::Raw, line),
            Operand::Register(_) | Operand::Constant(_) | Operand::Function(_) => operand.clone(),
        };
        let links = place.links.iter().map(|link| match link {
            Link::Index(operand) => Link::Index(fixed(operand)),
            Link::Field(operand) => Link::Field(fixed(operand)),
            Link::Append => Link::Append,
        });

        Place { links: links.collect(), base: place.base.clone() }
    }

    pub fn target(&mut self, expression: &Expression) -> Place {
        let line = self.unit.line(expression);
        let place = self.place(expression);
        match (&place.base, place.links.is_empty()) {
            (base, true) if self.is_receiver(base) => self.unit.fatal(line, "Cannot re-assign $this"),
            (Base::Late(LatePlace::Globals), true) => self.unit.fatal(line, "$GLOBALS can only be modified using the $GLOBALS[$name] = $value syntax"),
            _ => self.check_writable(expression, line),
        }

        place
    }

    fn assign(&mut self, left: &Expression, right: &Expression, line: Line) -> Operand {
        if let Form::List(elements) = form(left) {
            self.check_list_style(left, line);
            let source = if has_reference(left) {
                if !self.is_place(right) && !matches!(form(right), Form::Call) && !has_null_safe(right) {
                    self.unit.fatal(line, "Cannot assign reference to non referenceable value");
                }
                self.check_referable(right, line);
                match self.place(right) {
                    place if place.links.is_empty() && self.is_place(right) => Source::Place(Place::value(self.emit(Instruction::Refer(place), line))),
                    place => Source::Place(place),
                }
            } else {
                let value = self.expression(right);
                Source::Value(self.compute(Operator::Copy, vec![value], line))
            };
            self.destructure(elements, &source, line);

            return match source {
                Source::Value(value) => value,
                Source::Place(place) if self.is_place(right) => self.emit(Instruction::Refer(place), line),
                Source::Place(place) => self.load(place, Mode::Value, line),
            };
        }
        if let Form::Reference(operand) = form(right) {
            let cell = self.assign_reference(left, operand, line);

            return self.load(Place::value(cell), Mode::Value, line);
        }
        let place = self.target(left);
        let value = self.expression(right);

        self.store(place, value, line)
    }

    pub fn assign_reference(&mut self, left: &Expression, right: &Expression, line: Line) -> Operand {
        let place = self.target(left);
        self.check_referable(right, line);
        let source = self.place(right);
        let cell = self.emit(Instruction::Refer(source), line);
        self.emit(Instruction::Bind(place, cell.clone()), line);

        cell
    }

    fn assign_coalesce(&mut self, left: &Expression, right: &Expression, line: Line) -> Operand {
        let place = self.target(left);
        let (absent, present, end, result) = (self.block(), self.block(), self.block(), self.register());
        let old = self.load(place.clone(), Mode::Quiet, line);
        let test = self.compute(Operator::IsNull, vec![old.clone()], line);
        self.branch(test, absent, present, line);
        self.start(present);
        self.copy_into(result, old, line);
        self.jump(end, line);
        self.start(absent);
        let value = self.expression(right);
        let value = self.store(place, value, line);
        self.copy_into(result, value, line);
        self.jump_into(end, line);

        Operand::Register(result)
    }

    pub fn assign_to(&mut self, target: &Expression, value: Operand, line: Line) {
        match form(target) {
            Form::List(elements) => {
                self.check_list(target);
                self.destructure(elements, &Source::Value(value), line);
            }
            _ => {
                let place = self.target(target);
                self.store(place, value, line);
            }
        }
    }

    fn destructure(&mut self, elements: &[ArrayElement], source: &Source, line: Line) {
        if elements.iter().all(|element| matches!(element, ArrayElement::Missing(_))) {
            return self.unit.fatal(line, "Cannot use empty list");
        }
        let first = elements.iter().find(|element| !matches!(element, ArrayElement::Missing(_)));
        let has_keys = matches!(first, Some(ArrayElement::KeyValue(_)));
        for (position, element) in (0..).zip(elements) {
            let line = self.unit.line(element);
            let (key, target) = match element {
                ArrayElement::KeyValue(element) if has_keys => (self.expression(element.key), element.value),
                ArrayElement::Value(element) if !has_keys => (Operand::int(position), element.value),
                ArrayElement::Missing(_) if !has_keys => continue,
                ArrayElement::Missing(_) => return self.unit.fatal(line, "Cannot use empty array entries in keyed array assignment"),
                ArrayElement::KeyValue(_) | ArrayElement::Value(_) => {
                    return self.unit.fatal(line, "Cannot mix keyed and unkeyed array entries in assignments");
                }
                ArrayElement::Variadic(_) => return self.unit.fatal(line, "Spread operator is not supported in assignments"),
            };
            self.destructure_item(key, target, source, line);
        }
    }

    fn destructure_item(&mut self, key: Operand, target: &Expression, source: &Source, line: Line) {
        let place = match source {
            Source::Value(operand) => Place::value(operand.clone()),
            Source::Place(place) => place.clone(),
        };
        let place = place.with(Link::Index(key));
        match form(target) {
            Form::Reference(target) => {
                let cell = self.emit(Instruction::Refer(place), line);
                let target = self.target(target);
                self.emit(Instruction::Bind(target, cell), line);
            }
            Form::List(elements) if has_reference(target) => self.destructure(elements, &Source::Place(place), line),
            _ => {
                let value = self.load(place, Mode::List, line);
                self.assign_to(target, value, line);
            }
        }
    }

    pub fn array_item(&mut self, array: &Operand, key: Option<Operand>, value: &Expression, line: Line) {
        let place = Place::value(array.clone()).with(key.map_or(Link::Append, Link::Index));
        match form(value) {
            Form::Reference(target) => {
                self.check_referable(target, line);
                let target = self.place(target);
                let cell = self.emit(Instruction::Refer(target), line);
                self.emit(Instruction::Bind(place, cell), line);
            }
            _ => {
                let value = self.expression(value);
                self.store(place, value, line);
            }
        }
    }
}

pub fn has_reference(target: &Expression) -> bool {
    let has = |value: &Expression| matches!(form(value), Form::Reference(_)) || has_reference(value);
    let Form::List(elements) = form(target) else { return false };

    elements.iter().any(|element| match element {
        ArrayElement::KeyValue(element) => has(element.value),
        ArrayElement::Value(element) => has(element.value),
        ArrayElement::Variadic(_) | ArrayElement::Missing(_) => false,
    })
}
