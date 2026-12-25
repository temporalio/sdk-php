use super::body::Body;
use mago_syntax::cst::{Call, Expression};

impl<'arena> Body<'_, 'arena> {
    pub(super) fn is_a_clean_object(&self, object: &'arena Expression<'arena>) -> bool {
        let Expression::Call(Call::StaticMethod(call)) = object.unparenthesized() else {
            return false;
        };
        let maker = self.static_method(call.class, &call.method);
        let [callee] = maker.functions.as_slice() else {
            return false;
        };
        let name = |function| &self.classes.functions.row(function).name;
        let gives_a_clean_object = self.classes.borders.gives_a_clean_object;
        maker.is_known()
            && callee
                .function()
                .is_some_and(|function| gives_a_clean_object(name(function)))
    }
}
