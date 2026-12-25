use super::{Bind, content};
use crate::index::php;
use crate::index::value::Value;
use crate::language::Types;
use crate::lower::is_auto_global;
use twa_ir::graph::{Base, Constant, FunctionId, Name, Nothing, Place};
use twa_ir::value::Content;

const CONSTANT: &str = "const ";
const FILE: &str = "file ";
const VARIABLE: &str = "static ";
const STATIC: &str = "::";
const SESSION: &str = "_SESSION";
const ERROR_HANDLER: &str = "error handler";
const SAVED_ERROR_HANDLERS: &str = "saved error handlers";

pub enum Global {
    Constant(Name),
    File(Name),
    Field { class: Name, name: Name },
    Variable { function: FunctionId, class: Name, name: Name },
    ErrorHandler,
    SavedErrorHandlers,
}

impl Global {
    pub fn name(&self) -> Name {
        match self {
            Self::Constant(name) => format!("{CONSTANT}{name}").into(),
            Self::File(path) => format!("{FILE}{path}").into(),
            Self::Field { class, name } => format!("{class}{STATIC}{name}").into(),
            Self::ErrorHandler => ERROR_HANDLER.into(),
            Self::SavedErrorHandlers => SAVED_ERROR_HANDLERS.into(),
            Self::Variable { function, class, name } => format!("{VARIABLE}{} {class}{STATIC}{name}", function.0).into(),
        }
    }

    pub fn of(name: &str) -> Option<Self> {
        if let Some(name) = name.strip_prefix(CONSTANT) {
            return Some(Self::Constant(name.into()));
        }
        if let Some(path) = name.strip_prefix(FILE) {
            return Some(Self::File(path.into()));
        }
        match name {
            ERROR_HANDLER => return Some(Self::ErrorHandler),
            SAVED_ERROR_HANDLERS => return Some(Self::SavedErrorHandlers),
            _ => {}
        }
        let (class, name) = name.rsplit_once(STATIC)?;
        if let Some((function, class)) = class.strip_prefix(VARIABLE).and_then(|owner| owner.split_once(' ')) {
            return Some(Self::Variable { function: FunctionId(function.parse().ok()?), class: class.into(), name: name.into() });
        }

        Some(Self::Field { class: class.into(), name: name.into() })
    }

    pub fn place(&self) -> Place<Nothing> {
        Base::Global(self.name()).into()
    }
}

impl Bind<'_> {
    pub(super) fn global_content(&self, name: &str) -> Content {
        match Global::of(name) {
            Some(Global::Constant(name)) => {
                let is_of_php = php::is_always_present(&name) || self.index.global_constant(&name).is_empty();
                let of_php = || php::constant_content(&name).unwrap_or_else(Content::any);

                if is_of_php { of_php() } else { self.constant_start(&name).map_or_else(Content::any, |values| joined(&values)) }
            }
            Some(Global::File(_)) => Types::BOOL.content(),
            Some(Global::ErrorHandler | Global::SavedErrorHandlers) => Types::NULL.content(),
            Some(Global::Field { class, name }) => self.field_content(&class, &name),
            None if is_auto_global(name) && name != SESSION => Types::ARRAY.content(),
            Some(Global::Variable { .. }) | None => Content::any_or_absent(),
        }
    }

    pub(super) fn has_type(&self, name: &str) -> bool {
        let Some(Global::Field { class, name }) = Global::of(name) else { return false };

        self.index.class(&class).is_ok_and(|class| class.properties.get(&name).is_some_and(|property| property.hint.is_some()))
    }

    fn field_content(&self, class: &str, name: &str) -> Content {
        let Ok(class) = self.index.class(class) else { return Content::any_or_absent() };
        let Some(property) = class.properties.get(name) else { return Content::any_or_absent() };
        let mut known = content(property.hint.as_ref().map(|hint| property.scope.hint(hint)).as_ref());
        if property.is_without_value() {
            known.join(&Content::constant(Constant::Absent), &mut vec![]);
        }

        known
    }
}

fn joined(values: &[Value]) -> Content {
    let mut all = Content::default();
    for value in values {
        if let Value::Constant(constant) = value {
            all.join(&Content::constant(constant.clone()), &mut vec![]);
        }
    }

    all
}
