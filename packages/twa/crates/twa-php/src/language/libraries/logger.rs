use super::super::functions::{Fact, When, row};
use super::Library;
use twa_ir::effect::Read::{self, Output};

const OUTPUT: &[(When, Read)] = &[(When::Always, Output)];

const fn message(name: &'static str) -> Fact {
    row(name).holds_objects().reads(OUTPUT)
}

pub const LIBRARY: Library = Library {
    classes: &[
        "Psr\\Log\\LoggerInterface",
        "Psr\\Log\\NullLogger	psr\\log\\abstractlogger,psr\\log\\loggerinterface",
        "Psr\\Log\\InvalidArgumentException	exception,invalidargumentexception,logicexception,stringable,throwable",
    ],
    signatures: &[
        "psr\\log\\loggerinterface::alert	-	null	message:string,stringable:	context:array:?",
        "psr\\log\\loggerinterface::critical	-	null	message:string,stringable:	context:array:?",
        "psr\\log\\loggerinterface::debug	-	null	message:string,stringable:	context:array:?",
        "psr\\log\\loggerinterface::emergency	-	null	message:string,stringable:	context:array:?",
        "psr\\log\\loggerinterface::error	-	null	message:string,stringable:	context:array:?",
        "psr\\log\\loggerinterface::info	-	null	message:string,stringable:	context:array:?",
        "psr\\log\\loggerinterface::log	-	null	level:mixed:	message:string,stringable:	context:array:?",
        "psr\\log\\loggerinterface::notice	-	null	message:string,stringable:	context:array:?",
        "psr\\log\\loggerinterface::warning	-	null	message:string,stringable:	context:array:?",
    ],
    facts: &[
        message("psr\\log\\loggerinterface::alert"),
        message("psr\\log\\loggerinterface::critical"),
        message("psr\\log\\loggerinterface::debug"),
        message("psr\\log\\loggerinterface::emergency"),
        message("psr\\log\\loggerinterface::error"),
        message("psr\\log\\loggerinterface::info"),
        message("psr\\log\\loggerinterface::log").raises(&[(When::Always, "Psr\\Log\\InvalidArgumentException")]),
        message("psr\\log\\loggerinterface::notice"),
        message("psr\\log\\loggerinterface::warning"),
    ],
};
