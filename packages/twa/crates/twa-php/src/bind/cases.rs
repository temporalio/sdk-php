use super::fit::Fits;
use super::routine::Draft;
use super::{Bind, Made};
use crate::declaration::{ClassKind, Type};
use crate::index::Index;
use crate::index::class::Class;
use crate::index::value::Value;
use crate::language::{Operator, function};
use crate::late::{Instruction, Routine};
use twa_ir::graph::{Creation, End, Name, Operand, Parameter, Passing, Reach};
use twa_ir::value::Content;

pub(super) const WRONG_CASES: &str = "an enum with cases that PHP can refuse";
const VALUE: &str = "value";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Cases {
    All,
    From,
    TryFrom,
}

impl Cases {
    pub(super) fn of(class: &Class, method: &str) -> Option<Self> {
        if class.declaration.kind != ClassKind::Enum {
            return None;
        }
        match method.to_ascii_lowercase().as_str() {
            "cases" => Some(Self::All),
            "from" if class.declaration.backing.is_some() => Some(Self::From),
            "tryfrom" if class.declaration.backing.is_some() => Some(Self::TryFrom),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::All => "cases",
            Self::From => "from",
            Self::TryFrom => "tryfrom",
        }
    }

    pub(super) fn routine(self, bind: &Bind<'_>, class: &Name) -> Routine {
        let mut draft = Draft::default();
        let Ok(class) = bind.index.class(class) else { return draft.routine(class, &[], vec![]) };
        let cases: Vec<_> = class.constants.values().filter(|constant| constant.is_case).collect();
        let mut block = draft.block();
        if bind.has_wrong_cases(&class) {
            let unknown = draft.unknown(block, WRONG_CASES, Reach::Nothing);
            draft.end(block, End::Return(unknown));

            return self.with_value(draft, class.name());
        }
        let case = |draft: &mut Draft, block, name: &Name| draft.emit(block, Instruction::Call(bind.case(class.name(), name), vec![]));
        if self == Self::All {
            let all = cases.iter().map(|constant| case(&mut draft, block, &constant.name)).collect();
            let all = draft.compute(block, Operator::Array, all);
            draft.end(block, End::Return(all));

            return draft.routine(class.name(), &[], vec![]);
        }
        let is_int = class.declaration.backing == Some(Type::Int);
        let row = function(if is_int { "is_int" } else { "is_string" }).expect("a function of PHP").row();
        let condition = draft.emit(block, Instruction::Compute(row, vec![Operand::Slot(0)]));
        let (first, unclear) = (draft.block(), draft.block());
        draft.end(block, End::Branch { condition, then: first, otherwise: unclear });
        let unknown = draft.unknown(unclear, "a value of a different type for an enum", Reach::Nothing);
        draft.end(unclear, End::Return(unknown));
        block = first;
        for constant in cases {
            let Some(Value::Constant(value)) = constant.value.map(|value| bind.index.value(value, &constant.scope)) else {
                let unknown = draft.unknown(block, "the value of a case", Reach::Nothing);
                draft.end(block, End::Return(unknown));

                return self.with_value(draft, class.name());
            };
            let condition = draft.compute(block, Operator::Identical, vec![Operand::Slot(0), Operand::Constant(value)]);
            let (then, otherwise) = (draft.block(), draft.block());
            draft.end(block, End::Branch { condition, then, otherwise });
            let found = case(&mut draft, then, &constant.name);
            draft.end(then, End::Return(found));
            block = otherwise;
        }
        if self == Self::From {
            let quote = Operand::text(if is_int { "" } else { "\"" });
            let start = draft.compute(block, Operator::Concat, vec![quote, Operand::Slot(0)]);
            let rest = format!("{} is not a valid backing value for enum {}", if is_int { "" } else { "\"" }, class.name());
            let message = draft.compute(block, Operator::Concat, vec![start, Operand::text(rest)]);
            let error = draft.compute(block, Operator::Throwable, vec![Operand::text("ValueError"), message, Operand::NULL]);
            draft.end(block, End::Throw(error));
        }

        self.with_value(draft, class.name())
    }

    fn with_value(self, draft: Draft, class: &str) -> Routine {
        if self == Self::All {
            return draft.routine(class, &[], vec![]);
        }

        draft.routine(class, &[VALUE], vec![Parameter { slot: 0, passing: Passing::Value, is_variadic: false, default: None }])
    }
}

impl Bind<'_> {
    pub(super) fn has_wrong_cases(&self, class: &Class) -> bool {
        let Some(backing) = &class.declaration.backing else { return false };
        let mut known = vec![];
        for case in class.constants.values().filter(|constant| constant.is_case) {
            let Value::Constant(value) = self.index.case_field(class.name(), &case.name, b"value") else { return true };
            if known.contains(&value) || self.fits(&Content::constant(value.clone()), backing) != Fits::Always {
                return true;
            }
            known.push(value);
        }

        false
    }

    pub(super) fn case(&self, class: &Name, name: &Name) -> Operand {
        Operand::Function(self.add(Made::Case { class: class.clone(), name: name.clone() }))
    }
}

pub(super) fn case(index: &Index, class: &Name, name: &Name) -> Routine {
    let mut draft = Draft::default();
    let block = draft.block();
    let value = index.case_field(class, name, b"value");
    let mut fields = vec![("name".into(), Operand::text(&**name))];
    if let Value::Constant(value) = value {
        fields.push(("value".into(), Operand::Constant(value)));
    }
    let object = draft.emit(block, Instruction::New(Creation::Object { class: class.clone(), fields }));
    draft.end(block, End::Return(object));

    draft.routine(name, &[], vec![])
}
