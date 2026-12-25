use crate::engine::frame::{Bound, Frame, Held};
use crate::engine::object::Target;
use crate::engine::{Engine, Outcome};
use std::rc::Rc;
use twa_ir::graph::{Argument, Operand};
use twa_php::declaration::{ClassDeclaration, Declaration};
use twa_php::language::Mode;
use twa_php::late::{Called, Callee, Given, Instruction, Late, Step};

impl Engine<'_> {
    pub fn late_fallback(&mut self, frame: &mut Frame, step: &Step) -> Outcome<Held> {
        self.bound.entering.clear();
        match &step.instruction {
            Instruction::Late(Late::Give(given)) => self.give_late(frame, given),
            Instruction::Late(Late::Call(called)) => self.call_late(frame, called),
            Instruction::Late(Late::Declare(declaration, value)) => {
                let declaration = self.own_declaration(frame, declaration).unwrap_or_else(|| declaration.clone());

                self.late(frame, &Late::Declare(declaration, value.clone()))
            }
            Instruction::Late(Late::Prepare(callee)) => self.prepare_late(frame, callee).map(|bound| Held::Call(Box::new(bound))),
            _ => self.run_step(frame, step),
        }
    }

    fn own_declaration(&self, frame: &Frame, wanted: &Declaration) -> Option<Rc<Declaration>> {
        let routine = &self.compiled[frame.id.0 as usize].routine;
        let is_same = |own: &Declaration| match (own, wanted) {
            (Declaration::Function(own), Declaration::Function(wanted)) => self.own_function(*wanted) == Some(*own),
            (Declaration::EarlyClass(own), Declaration::EarlyClass(wanted)) | (Declaration::Class(own), Declaration::Class(wanted)) => {
                own.line == wanted.line && (own.name == wanted.name || self.is_same_anonymous(own, wanted))
            }
            _ => false,
        };
        let declared = |step: &Step| match &step.instruction {
            Instruction::Late(Late::Declare(own, _)) if is_same(own) => Some(own.clone()),
            _ => None,
        };
        let own = routine.blocks.iter().flat_map(|block| &block.steps).find_map(declared)?;

        Some(match (&*own, wanted) {
            (Declaration::Class(own), Declaration::Class(wanted)) if own.name != wanted.name => {
                Rc::new(Declaration::Class(ClassDeclaration { name: wanted.name.clone(), ..(**own).clone() }.into()))
            }
            _ => own,
        })
    }

    fn is_same_anonymous(&self, own: &ClassDeclaration, wanted: &ClassDeclaration) -> bool {
        let position = |class: &ClassDeclaration| class.name.rsplit_once('$').and_then(|(_, position)| usize::from_str_radix(position, 16).ok());

        own.is_anonymous && wanted.is_anonymous && position(wanted).map(|position| position + self.bound.first) == position(own)
    }

    fn give_late(&mut self, frame: &mut Frame, given: &Given) -> Outcome<Held> {
        let bound = match &given.callee {
            Callee::New(class) => {
                let class = self.class_of(frame, class)?;

                class.method("__construct").map_or_else(|| Bound::plain(Target::Nothing), |method| Bound::plain(Target::User(method.clone())))
            }
            callee => self.prepare_late(frame, callee)?,
        };
        if self.is_by_reference(&bound, given.position, given.name.as_ref()) {
            return self.refer(frame, &given.place);
        }

        self.load(frame, &given.place, Mode::Value)
    }

    fn call_late(&mut self, frame: &mut Frame, called: &Called) -> Outcome<Held> {
        let bound = self.prepare_late(frame, &called.callee)?;
        let mut arguments = called.arguments.clone();
        for (position, argument) in called.arguments.iter().enumerate() {
            let name = if let Argument::Named(name, _) = argument { Some(name) } else { None };
            let is_shared = !matches!(argument, Argument::Spread(_)) && self.is_by_reference(&bound, position, name);
            if is_shared && !matches!(self.held(frame, argument.operand())?, Held::Cell(_)) {
                let place = called.places.iter().find(|(index, _)| *index == position);
                let Some((_, place)) = place else { return Err(self.unknown("Argument", "a value for a reference")) };
                let shared = self.refer(frame, place)?;
                let register = frame.registers.len();
                frame.registers.push(shared);
                arguments[position] = match argument {
                    Argument::Named(name, _) => Argument::Named(name.clone(), Operand::Register(register)),
                    _ => Argument::Value(Operand::Register(register)),
                };
            }
        }
        let result = self.call_bound(frame, bound, &arguments);
        frame.registers.truncate(frame.routine.registers);

        result
    }

    fn prepare_late(&mut self, frame: &mut Frame, callee: &Callee) -> Outcome<Bound> {
        if let Callee::Above { class, name, is_forward, .. } = callee {
            let class = self.required_class(class)?;
            let name = self.operand(frame, name)?;
            let name = self.name_of(&name)?;

            return self.static_method(&class, &name, *is_forward);
        }
        match self.prepare(frame, callee)? {
            Held::Call(bound) => Ok(*bound),
            _ => Err(self.unknown("Call", "no call")),
        }
    }
}
