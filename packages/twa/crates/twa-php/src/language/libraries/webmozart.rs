use super::super::functions::When::{Always, HasFormat};
use super::super::functions::{Fact, Gives, row};
use super::super::types::Types;
use super::Library;

const fn assertion(name: &'static str) -> Fact {
    row(name).raises(&[(Always, "InvalidArgumentException"), (HasFormat(1), "Error")]).gives(Gives::ArgumentOr(0, Types::NULL))
}

pub const LIBRARY: Library = Library {
    classes: &[
        "Webmozart\\Assert\\Assert",
        "Webmozart\\Assert\\InvalidArgumentException	exception,invalidargumentexception,logicexception,stringable,throwable",
    ],
    signatures: &[
        "webmozart\\assert\\assert::integer	-s	mixed	value:mixed:	message:string:?",
        "webmozart\\assert\\assert::isarray	-s	mixed	value:mixed:	message:string:?",
        "webmozart\\assert\\assert::isinstanceof	-s	mixed	value:mixed:	class:string:	message:string:?",
        "webmozart\\assert\\assert::notempty	-s	mixed	value:mixed:	message:string:?",
        "webmozart\\assert\\assert::notnull	-s	mixed	value:mixed:	message:string:?",
        "webmozart\\assert\\assert::string	-s	mixed	value:mixed:	message:string:?",
        "webmozart\\assert\\assert::stringnotempty	-s	mixed	value:mixed:	message:string:?",
    ],
    facts: &[
        assertion("webmozart\\assert\\assert::integer").holds_objects(),
        assertion("webmozart\\assert\\assert::isarray").holds_objects(),
        assertion("webmozart\\assert\\assert::isinstanceof").raises(&[(Always, "InvalidArgumentException"), (HasFormat(2), "Error")]).holds_objects(),
        assertion("webmozart\\assert\\assert::notempty").holds_objects(),
        assertion("webmozart\\assert\\assert::notnull").holds_objects(),
        assertion("webmozart\\assert\\assert::string").holds_objects(),
        assertion("webmozart\\assert\\assert::stringnotempty").holds_objects(),
    ],
};
