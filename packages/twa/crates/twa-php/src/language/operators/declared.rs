use std::rc::Rc;
use twa_ir::graph::{Meaning, Row};

macro_rules! rows {
    ($kind:ident $first:literal { $($variant:ident $name:literal $can_throw:literal $meaning:ident,)* }) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum $kind {
            $($variant,)*
        }

        impl $kind {
            pub const ALL: &'static [Self] = &[$(Self::$variant,)*];

            pub fn name(self) -> &'static str {
                match self {
                    $(Self::$variant => $name,)*
                }
            }

            fn made(self) -> Rc<Row> {
                let (can_throw, meaning) = match self {
                    $(Self::$variant => ($can_throw, Meaning::$meaning),)*
                };

                Rc::new(Row { number: $first + self as usize, name: self.name().into(), meaning, fold: self.fold(), can_throw })
            }

            pub fn row(self) -> Rc<Row> {
                thread_local! {
                    static ROWS: Vec<Rc<Row>> = $kind::ALL.iter().map(|kind| kind.made()).collect();
                }

                ROWS.with(|rows| rows[self as usize].clone())
            }

            pub fn of(row: &Row) -> Option<Self> {
                row.number.checked_sub($first).and_then(|position| Self::ALL.get(position)).copied()
            }
        }
    };
}

rows!(Operator 0 {
    Add "+" true Other,
    Subtract "-" true Other,
    Multiply "*" true Other,
    Divide "/" true Other,
    Modulo "%" true Other,
    Power "**" true Other,
    Concat "." true Other,
    And "&" true Other,
    Or "|" true Other,
    Xor "^" true Other,
    ShiftLeft "<<" true Other,
    ShiftRight ">>" true Other,
    Complement "~" true Other,
    Plus "plus" true Other,
    Negate "negate" true Other,
    Not "!" false Not,
    LogicalXor "xor" false Other,
    Increment "increment" true Other,
    Decrement "decrement" true Other,
    Equal "==" true Equal,
    NotEqual "!=" true NotEqual,
    Identical "===" false Same,
    NotIdentical "!==" false NotSame,
    Less "<" true Less,
    LessOrEqual "<=" true LessOrEqual,
    Compare "<=>" true Other,
    ToBool "bool" false Truth,
    ToInt "int" false Other,
    ToFloat "float" false Other,
    ToText "text" true Other,
    ToArray "to_array" false Other,
    ToObject "to_object" false Other,
    ToNull "to_null" false Other,
    Copy "copy" false Copy,
    IsNull "is_null" false Other,
    Array "array" false List,
    Spread "spread" true Other,
    Unmatched "unmatched" true Other,
    Chain "chain_errors" false Other,
    Clone "clone" true Other,
    Silence "silence" false Other,
    Restore "restore" false Other,
    Echo "echo" true Other,
    Items "items" true Other,
    Count "count" false Other,
    ItemAt "item_at" false ItemAt,
    KeyAt "key_at" false Other,
    Map "map" true Map,
    WithElement "with_element" true Other,
    WithLast "with_last" true Other,
    Throwable "throwable" true Other,
    InstanceOf "instance_of" false Other,
    Typed "typed" true Other,
    Converted "converted" true Other,
    Claimed "claimed" false Claim,
    NoObject "no_object" true Other,
    Offset "offset" true Other,
    Destroy "destroy" true Other,
});

rows!(Mode 100 {
    Value "value" false Copy,
    Quiet "quiet" false Copy,
    Update "update" true Change,
    Step "step" true Change,
    List "list" false Copy,
    IsSet "is_set" true Other,
    IsEmpty "is_empty" true Other,
    Exists "exists" false Other,
    Raw "raw" false Copy,
    Property "property" true Copy,
});
