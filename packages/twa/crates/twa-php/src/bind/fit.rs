use super::content::is_cell;
use super::{Bind, content};
use crate::declaration::Type;
use crate::language::{self, Raises, Types};
use twa_ir::graph::{Constant, Name};
use twa_ir::value::{Atom, Content, Kinds};

const CLOSURE: &str = "Closure";
const GENERATOR: &str = "Generator";
const TEXT_METHOD: &str = "__tostring";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Fits {
    Never,
    Perhaps,
    Always,
}

pub(super) struct Fitted {
    pub content: Content,
    pub raises: Raises,
    pub is_changed: bool,
}

impl Fitted {
    pub fn is_same(&self) -> bool {
        !self.is_changed && self.raises == Raises::NOTHING
    }
}

impl Bind<'_> {
    pub(super) fn fitted(&self, value: &Content, hint: &Type, is_strict: bool) -> Fitted {
        let is_mixed = value.single().is_none() && value.has(&Constant::Absent);
        let mut value = value.clone();
        if is_mixed {
            value = value.without(&Constant::Absent);
            value.join(&Content::constant(Constant::Null), &mut vec![]);
        }
        let part = |wanted: Fits| value.keep(|part| self.fits(part, hint) == wanted);
        let (never, perhaps) = (part(Fits::Never), part(Fits::Perhaps));
        let mut result = Fitted { content: part(Fits::Always), raises: Raises::NOTHING, is_changed: false };
        if !perhaps.is_nothing() {
            let types = Types::of(&perhaps);
            let known = if takes_callable(hint) { perhaps.clone() } else { perhaps.keep(|part| !part.atoms().is_empty()) };
            let named = content(Some(hint)).keep(|part| Types::of(part).is_only(types));
            result.content.join(&known, &mut vec![]);
            result.content.join(&named, &mut vec![]);
            result.raises |= Raises::TYPE_ERROR;
        }
        for part in [&never, &perhaps] {
            Types::of(part).each().for_each(|own| self.convert(own, part, hint, is_strict, &mut result));
        }

        result
    }

    fn convert(&self, own: Types, value: &Content, hint: &Type, is_strict: bool, result: &mut Fitted) {
        let wanted = scalars(hint);
        let mut give = |types: Types, raises: Raises| {
            result.content.join(&types.content(), &mut vec![]);
            result.raises |= raises;
            result.is_changed = true;
        };
        if own == Types::INT && wanted.has(Types::FLOAT) && !wanted.has(Types::INT) {
            return give(Types::FLOAT, Raises::NOTHING);
        }
        let is_scalar = own.is_only(Types::SCALAR) && (wanted.has(Types::NUMBER | Types::TEXT) || Types::BOOL.is_only(wanted));
        if is_scalar && !is_strict {
            let is_sure = wanted.has(Types::TEXT) || Types::BOOL.is_only(wanted) || own.is_only(Types::BOOL);

            return give(wanted, if is_sure { Raises::NOTHING } else { Raises::TYPE_ERROR });
        }
        if own == Types::OBJECT && wanted.has(Types::TEXT) && !is_strict && self.has_text(value) {
            return give(Types::TEXT, Raises::TYPE_ERROR | Raises::RUNS_OUTSIDE_CODE);
        }
        result.raises |= Raises::TYPE_ERROR;
    }

    fn has_text(&self, value: &Content) -> bool {
        let has_method = |class: &Name| self.index.class(class).and_then(|class| class.method(TEXT_METHOD)).map_or(true, |method| method.is_some());
        let mut atoms = value.atoms().iter().filter_map(|atom| if let Atom::Object(_, class) = atom { Some(class) } else { None });

        value.kinds().has(Kinds::OBJECT) || !value.classes().is_empty() || atoms.any(has_method)
    }

    pub(super) fn fits(&self, value: &Content, hint: &Type) -> Fits {
        let types = Types::of(value);
        let only = |wanted: Types| if types.is_only(wanted) { Fits::Always } else { Fits::Never };
        if is_cell(value) {
            return Fits::Perhaps;
        }
        match hint {
            Type::Mixed => only(Types::MIXED),
            Type::Null | Type::Void => only(Types::NULL),
            Type::Bool => only(Types::BOOL),
            Type::True => only(Types::TRUE),
            Type::False => only(Types::FALSE),
            Type::Int => only(Types::INT),
            Type::Float => only(Types::FLOAT),
            Type::Text => only(Types::TEXT),
            Type::Array => only(Types::ARRAY),
            Type::Object => only(Types::ANY_OBJECT),
            Type::Never => Fits::Never,
            Type::Iterable => only(Types::ARRAY).max(self.fits_class(value, "Traversable")),
            Type::Callable if types.is_only(Types::CLOSURE) => Fits::Always,
            Type::Callable => only(Types::TEXT | Types::ARRAY | Types::OBJECT).min(Fits::Perhaps),
            Type::Class(name) => self.fits_class(value, name),
            Type::Late | Type::Scope | Type::Parent => only(Types::ANY_OBJECT).min(Fits::Perhaps),
            Type::Nullable(inner) => only(Types::NULL).max(self.fits(value, inner)),
            Type::Union(members) => members.iter().map(|member| self.fits(value, member)).max().unwrap_or(Fits::Never),
            Type::Intersection(members) => members.iter().map(|member| self.fits(value, member)).min().unwrap_or(Fits::Always),
        }
    }

    fn fits_class(&self, value: &Content, wanted: &str) -> Fits {
        let types = Types::of(value);
        if types == Types::CLOSURE {
            return self.of_class(CLOSURE, wanted, Fits::Never);
        }
        if types != Types::OBJECT {
            return Fits::Never;
        }
        match value.atoms() {
            [Atom::Object(_, class)] => self.of_class(class, wanted, Fits::Never),
            [Atom::Coroutine(_)] => self.of_class(GENERATOR, wanted, Fits::Never),
            _ => value.classes().first().map_or(Fits::Perhaps, |class| self.of_class(class, wanted, Fits::Perhaps)),
        }
    }

    fn of_class(&self, class: &str, wanted: &str, otherwise: Fits) -> Fits {
        let known = self.index.class(class).and_then(|class| self.index.is_a(&class, wanted));
        match known.map_err(|_| language::is_known_class(class).then(|| language::is_a(class, wanted))) {
            Ok(true) | Err(Some(true)) => Fits::Always,
            Ok(false) | Err(Some(false)) => otherwise,
            Err(None) => Fits::Perhaps,
        }
    }
}

pub(super) fn scalars(hint: &Type) -> Types {
    match hint {
        Type::Bool | Type::True | Type::False | Type::Int | Type::Float | Type::Text => Types::of(&content(Some(hint))),
        Type::Nullable(inner) => scalars(inner),
        Type::Union(members) => members.iter().fold(Types::NONE, |all, member| all | scalars(member)),
        _ => Types::NONE,
    }
}

fn takes_callable(hint: &Type) -> bool {
    match hint {
        Type::Callable => true,
        Type::Nullable(inner) => takes_callable(inner),
        Type::Union(members) | Type::Intersection(members) => members.iter().any(takes_callable),
        _ => false,
    }
}
