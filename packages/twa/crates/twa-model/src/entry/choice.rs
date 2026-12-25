use super::builder::Builder;
use crate::sdk::CONTRACT;
use twa_ir::graph::{Argument, End, FunctionId, Name, Operand};
use twa_php::bind::Bind;
use twa_php::language::Operator;

pub fn choice(bind: &Bind<'_>, method: &Name, contracts: &[Name], count: usize) -> FunctionId {
    let mut builder = Builder::new(bind);
    let stub = builder.parameter("stub");
    let arguments: Vec<_> = (0..count).map(|position| Argument::Value(builder.parameter(&format!("argument{position}")))).collect();
    let contract = builder.field(&stub, &CONTRACT.into());
    for name in &contracts[1..] {
        let condition = builder.compute(Operator::Identical.row(), vec![contract.clone(), Operand::text(&**name)]);
        let then = builder.next() + 1;
        builder.close(End::Branch { condition, then, otherwise: then + 1 });
        let value = builder.call(stub.clone(), method, arguments.clone());
        builder.close(End::Return(value));
    }
    let value = builder.call(stub, method, arguments);
    builder.close(End::Return(value));

    builder.share(method, format!("{method} {count} {}", contracts.join(" ")).into())
}
