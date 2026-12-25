use super::super::types::Types;
use super::fact::{Fact, Gives, row};
use super::when::When::{self, Above, Always, Below, Both, Flag, Given, NoneOf, OfClass, Surely};
use twa_ir::effect::Read::{self, Environment, Random, Setting};

const KEYS: Types = Types::KEY;
const LARGE: i64 = 1_000_000;

const LOCALE: When = Both(&Flag(1, 4), &Flag(1, 1));
const OWN_LOCALE: When = Both(&Flag(0, 4), &Flag(0, 1));
const NEXT_LOCALE: When = Both(&Flag(2, 4), &Flag(2, 1));
const BY_LOCALE: &[(When, Read)] = &[(Surely(&LOCALE), Environment), (LOCALE, Setting)];
const BY_OWN_LOCALE: &[(When, Read)] = &[(Surely(&OWN_LOCALE), Environment), (OWN_LOCALE, Setting)];
const BY_ANY_LOCALE: &[(When, Read)] =
    &[(Surely(&LOCALE), Environment), (Surely(&NEXT_LOCALE), Environment), (LOCALE, Setting), (NEXT_LOCALE, Setting), (Given(3), Setting)];
pub(super) const OF_LIVING: &[(When, Read)] = &[(OfClass(0, "WeakMap"), Environment)];

pub const ROWS: &[Fact] = &[
    row("array_change_key_case").before(5).holds_objects().gives(Gives::ItemsOf(&[0])),
    row("array_change_key_case").since(5).holds_objects().gives(Gives::ItemsOf(&[0])).raises(&[(NoneOf(1, &[0, 1]), "ValueError")]),
    row("array_chunk").holds_objects().gives(Gives::GroupsOf(0)).raises(&[(Below(1, 1), "ValueError")]),
    row("array_combine").gives(Gives::ItemsOf(&[1])).raises(&[(Always, "ValueError")]),
    row("array_count_values").holds_objects().gives(Gives::ArrayOf(Types::INT)),
    row("array_diff").gives(Gives::ItemsOf(&[0])),
    row("array_diff_assoc").gives(Gives::ItemsOf(&[0])),
    row("array_diff_key").holds_objects().gives(Gives::ItemsOf(&[0])),
    row("array_fill").holds_objects().gives(Gives::ArrayOfOperand(2)).raises(&[
        (Below(1, 0), "ValueError"),
        (Above(1, LARGE), "ValueError"),
        (Above(0, LARGE), "Error"),
    ]),
    row("array_fill_keys").gives(Gives::ArrayOfOperand(1)),
    row("array_first").holds_objects().gives(Gives::ItemOf(0, Types::NULL)),
    row("array_flip").holds_objects().gives(Gives::ArrayOf(KEYS)),
    row("array_intersect").gives(Gives::ItemsOf(&[0])),
    row("array_intersect_assoc").gives(Gives::ItemsOf(&[0])),
    row("array_intersect_key").holds_objects().gives(Gives::ItemsOf(&[0])),
    row("array_is_list").holds_objects(),
    row("array_key_exists").holds_objects(),
    row("array_key_first").holds_objects(),
    row("array_key_last").holds_objects(),
    row("array_keys").gives(Gives::ArrayOf(KEYS)),
    row("array_last").holds_objects().gives(Gives::ItemOf(0, Types::NULL)),
    row("array_merge").holds_objects().gives(Gives::ItemsOfAll),
    row("array_multisort").reads(BY_ANY_LOCALE).can_raise_anything(),
    row("array_pad").holds_objects().gives(Gives::ItemsAnd(0, 2)).raises(&[(Above(1, LARGE), "ValueError"), (Below(1, -LARGE), "ValueError")]),
    row("array_pop").holds_objects().gives(Gives::ItemOf(0, Types::NULL)).writes(Gives::ItemsOf(&[0])),
    row("array_product"),
    row("array_push").holds_objects().raises(&[(Always, "Error")]).writes(Gives::ItemsAnd(0, 1)),
    row("array_rand").holds_objects().reads(&[(Always, Random)]).raises(&[(Always, "ValueError")]),
    row("array_replace").holds_objects().gives(Gives::ItemsOfAll),
    row("array_reverse").holds_objects().gives(Gives::ItemsOf(&[0])),
    row("array_search"),
    row("array_shift").holds_objects().gives(Gives::ItemOf(0, Types::NULL)).writes(Gives::ItemsOf(&[0])),
    row("array_slice").holds_objects().gives(Gives::ItemsOf(&[0])),
    row("array_sum"),
    row("array_unique").gives(Gives::ItemsOf(&[0])).reads(BY_LOCALE),
    row("array_unshift").holds_objects().writes(Gives::ItemsAnd(0, 1)),
    row("array_values").holds_objects().gives(Gives::ItemsOf(&[0])),
    row("arrayiterator::asort").can_raise_anything().reads(BY_OWN_LOCALE),
    row("arrayiterator::ksort").can_raise_anything().reads(BY_OWN_LOCALE),
    row("arrayobject::asort").can_raise_anything().reads(BY_OWN_LOCALE),
    row("arrayobject::ksort").can_raise_anything().reads(BY_OWN_LOCALE),
    row("arsort").writes(Gives::ItemsOf(&[0])).reads(BY_LOCALE),
    row("asort").writes(Gives::ItemsOf(&[0])).reads(BY_LOCALE),
    row("array_splice").holds_objects().gives(Gives::ItemsOf(&[0])).writes(Gives::Types(Types::ARRAY)),
    row("count").holds_objects().reads(OF_LIVING).gives(Gives::CountOf(0)).raises(&[(Below(1, 0), "ValueError"), (Above(1, 1), "ValueError")]),
    row("current").holds_objects().gives(Gives::CurrentOf(0)),
    row("end").holds_objects().gives(Gives::ItemOf(0, Types::FALSE)).writes(Gives::ItemsOf(&[0])),
    row("in_array"),
    row("key").holds_objects(),
    row("key_exists").holds_objects(),
    row("krsort").holds_objects().writes(Gives::ItemsOf(&[0])).reads(BY_LOCALE),
    row("ksort").holds_objects().writes(Gives::ItemsOf(&[0])).reads(BY_LOCALE),
    row("natcasesort").writes(Gives::ItemsOf(&[0])),
    row("natsort").writes(Gives::ItemsOf(&[0])),
    row("next").holds_objects().gives(Gives::CurrentOf(0)).writes(Gives::ItemsOf(&[0])),
    row("pos").holds_objects().gives(Gives::CurrentOf(0)),
    row("prev").holds_objects().gives(Gives::CurrentOf(0)).writes(Gives::ItemsOf(&[0])),
    row("range").raises(&[(Given(2), "ValueError"), (Always, "ValueError")]),
    row("reset").holds_objects().gives(Gives::ItemOf(0, Types::FALSE)).writes(Gives::ItemsOf(&[0])),
    row("rsort").writes(Gives::ItemsOf(&[0])).reads(BY_LOCALE),
    row("shuffle").holds_objects().reads(&[(Always, Random)]).writes(Gives::ItemsOf(&[0])),
    row("sizeof").holds_objects().reads(OF_LIVING).gives(Gives::CountOf(0)).raises(&[(Below(1, 0), "ValueError"), (Above(1, 1), "ValueError")]),
    row("sort").writes(Gives::ItemsOf(&[0])).reads(BY_LOCALE),
];
