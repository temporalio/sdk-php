use crate::bind::routine::Draft;
use crate::bind::{Bind, Made};
use crate::language::{self, Function};
use crate::late::{Block, Called, Callee, ClassReference, Late, Routine, Step};
use twa_ir::graph::{Argument, End, Name, Operand, Parameter, Passing};

pub(super) fn native(bind: &Bind<'_>, function: Function) -> Routine {
    let slots: Vec<Name> = function.parameters().iter().map(|parameter| parameter.name.into()).collect();
    let own = function.parameters().iter().enumerate();
    let default = |own: &language::Parameter| (own.is_optional && !own.is_variadic).then(|| bind.add(Made::Absent));
    let parameters = own.map(|(slot, own)| Parameter { slot, passing: Passing::Value, is_variadic: own.is_variadic, default: default(own) }).collect();

    routine(function.name().into(), Callee::Function(vec![function.name().into()]), slots, parameters)
}

pub(super) fn library(bind: &Bind<'_>, class: &Name, method: &Name) -> Routine {
    let found = bind.index.class(class).ok().and_then(|class| class.method(method).ok().flatten());
    let (slots, parameters) = found.map_or_else(Default::default, |method| {
        let own = &bind.index.routine(method.function).routine;
        let slots: Vec<Name> = own.parameters.iter().map(|parameter| own.slots[parameter.slot].clone()).collect();

        (slots, own.parameters.iter().enumerate().map(|(slot, parameter)| Parameter { slot, ..*parameter }).collect())
    });
    let callee = Callee::ClassMethod { class: ClassReference::Named(class.clone()), name: Operand::text(&**method) };

    routine(format!("{class}::{method}").into(), callee, slots, parameters)
}

pub(super) fn absent() -> Routine {
    let mut draft = Draft::default();
    let block = draft.block();
    draft.end(block, End::Return(Operand::ABSENT));

    draft.routine("absent", &[], vec![])
}

fn routine(name: Name, callee: Callee, slots: Vec<Name>, parameters: Vec<Parameter>) -> Routine {
    let pass = |parameter: &Parameter| {
        let value = Operand::Slot(parameter.slot);

        if parameter.is_variadic { Argument::Spread(value) } else { Argument::Value(value) }
    };
    let called = Called { callee, arguments: parameters.iter().map(pass).collect(), places: vec![], fixed: vec![], is_weak: false };
    let call = Step { into: Some(0), instruction: Late::Call(Box::new(called)).into(), line: 0 };
    let block = Block { steps: vec![call], end: End::Return(Operand::Register(0)), line: 0, handler: None, error: None, abandon: None };

    Routine { name, slots, receiver: None, captures: vec![], parameters, is_coroutine: false, registers: 1, blocks: vec![block] }
}
