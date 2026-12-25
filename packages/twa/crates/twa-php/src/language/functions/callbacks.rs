use super::super::types::Types;
use super::arrays::OF_LIVING;
use super::fact::{Fact, Gives, row};
use super::when::When::{Always, Given, NoneOf};

pub const ROWS: &[Fact] = &[
    row("array_all"),
    row("array_any"),
    row("array_diff_uassoc").gives(Gives::ItemsOf(&[0])).last_callbacks(1),
    row("array_diff_ukey").gives(Gives::ItemsOf(&[0])).last_callbacks(1),
    row("array_filter").before(5).gives(Gives::ItemsOf(&[0])).holds_objects(),
    row("array_filter").since(5).gives(Gives::ItemsOf(&[0])).holds_objects().raises(&[(NoneOf(2, &[0, 1, 2]), "ValueError")]),
    row("array_find").gives(Gives::ItemOf(0, Types::NULL)).may_give(Types::NULL),
    row("array_find_key"),
    row("array_intersect_uassoc").gives(Gives::ItemsOf(&[0])).last_callbacks(1),
    row("array_intersect_ukey").gives(Gives::ItemsOf(&[0])).last_callbacks(1),
    row("array_map").raises(&[(Given(2), "TypeError")]),
    row("array_reduce"),
    row("array_udiff").gives(Gives::ItemsOf(&[0])).last_callbacks(1),
    row("array_udiff_assoc").gives(Gives::ItemsOf(&[0])).last_callbacks(1),
    row("array_udiff_uassoc").gives(Gives::ItemsOf(&[0])).last_callbacks(2),
    row("array_uintersect").gives(Gives::ItemsOf(&[0])).last_callbacks(1),
    row("array_uintersect_assoc").gives(Gives::ItemsOf(&[0])).last_callbacks(1),
    row("array_uintersect_uassoc").gives(Gives::ItemsOf(&[0])).last_callbacks(2),
    row("array_walk").writes(Gives::Types(Types::ARRAY)),
    row("call_user_func"),
    row("call_user_func_array").raises(&[(Always, "Error"), (Always, "ArgumentCountError")]),
    row("iterator_apply").reads(OF_LIVING),
    row("preg_replace_callback").writes(Gives::Types(Types::INT)),
    row("uasort").writes(Gives::ItemsOf(&[0])),
    row("uksort").writes(Gives::ItemsOf(&[0])),
    row("usort").writes(Gives::ItemsOf(&[0])),
];
