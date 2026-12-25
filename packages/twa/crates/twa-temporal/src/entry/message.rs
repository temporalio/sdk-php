use super::builder::Builder;
use twa_ir::graph::FunctionId;
use twa_php::bind::Bind;
use twa_php::index::class::Method;

pub fn message(bind: &Bind<'_>, handler: &Method) -> FunctionId {
    let mut builder = Builder::new(bind);
    let object = builder.parameter("workflow");
    let arguments = builder.arguments(handler);
    let value = builder.call(object, &handler.name, arguments);

    builder.finish(&handler.name, value, bind.index.routine(handler.function).routine.is_coroutine)
}
