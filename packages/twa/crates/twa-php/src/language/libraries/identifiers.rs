use super::super::functions::When::{Always, Given, Missing};
use super::super::functions::{When, row};
use super::Library;
use twa_ir::effect::Read::{self, Clock, Random};

const RANDOM: &[(When, Read)] = &[(Always, Random)];
const TIMED: &[(When, Read)] = &[(Always, Clock), (Always, Random)];
const INVALID: &[(When, &str)] = &[(Always, "InvalidArgumentException")];

pub const LIBRARY: Library = Library {
    classes: &[
        "Ramsey\\Uuid\\UuidInterface	jsonserializable,serializable,stringable",
        "Ramsey\\Uuid\\Uuid	jsonserializable,ramsey\\uuid\\uuidinterface,serializable,stringable",
        "Symfony\\Component\\Uid\\AbstractUid	jsonserializable,stringable",
        "Symfony\\Component\\Uid\\Uuid	jsonserializable,stringable,symfony\\component\\uid\\abstractuid",
        "Symfony\\Component\\Uid\\UuidV4	jsonserializable,stringable,symfony\\component\\uid\\abstractuid,symfony\\component\\uid\\uuid",
        "Symfony\\Component\\Uid\\UuidV7	jsonserializable,stringable,symfony\\component\\uid\\abstractuid,symfony\\component\\uid\\uuid",
        "Symfony\\Component\\Uid\\NilUuid	jsonserializable,stringable,symfony\\component\\uid\\abstractuid,symfony\\component\\uid\\uuid",
        "Symfony\\Component\\Uid\\Ulid	jsonserializable,stringable,symfony\\component\\uid\\abstractuid",
    ],
    signatures: &[
        "ramsey\\uuid\\uuid::fromstring	-s	ramsey\\uuid\\uuidinterface	uuid:string:",
        "ramsey\\uuid\\uuid::isvalid	-s	bool	uuid:string:",
        "ramsey\\uuid\\uuid::uuid4	-s	ramsey\\uuid\\uuidinterface",
        "ramsey\\uuid\\uuid::uuid7	-s	ramsey\\uuid\\uuidinterface	datetime:datetimeinterface,null:?",
        "ramsey\\uuid\\uuidinterface::equals	-	bool	other:null,object:",
        "ramsey\\uuid\\uuidinterface::getbytes	-	string",
        "ramsey\\uuid\\uuidinterface::tostring	-	string",
        "symfony\\component\\uid\\abstractuid::equals	-	bool	other:mixed:",
        "symfony\\component\\uid\\abstractuid::tobase32	-	string",
        "symfony\\component\\uid\\abstractuid::tobase58	-	string",
        "symfony\\component\\uid\\abstractuid::tobinary	-	string",
        "symfony\\component\\uid\\abstractuid::torfc4122	-	string",
        "symfony\\component\\uid\\abstractuid::tostring	-	string",
        "symfony\\component\\uid\\niluuid::__construct	-	null",
        "symfony\\component\\uid\\ulid::__construct	-	null	ulid:null,string:?",
        "symfony\\component\\uid\\ulid::generate	-s	string	time:datetimeinterface,null:?",
        "symfony\\component\\uid\\uuid::fromstring	-s	symfony\\component\\uid\\uuid	uuid:string:",
        "symfony\\component\\uid\\uuid::isvalid	-s	bool	uuid:string:	format:int:?",
        "symfony\\component\\uid\\uuid::torfc4122	-	string",
        "symfony\\component\\uid\\uuid::v4	-s	symfony\\component\\uid\\uuidv4",
        "symfony\\component\\uid\\uuid::v7	-s	symfony\\component\\uid\\uuidv7",
        "symfony\\component\\uid\\uuidv4::__construct	-	null	uuid:null,string:?",
        "symfony\\component\\uid\\uuidv7::__construct	-	null	uuid:null,string:?",
    ],
    facts: &[
        row("ramsey\\uuid\\uuid::fromstring").raises(INVALID),
        row("ramsey\\uuid\\uuid::isvalid"),
        row("ramsey\\uuid\\uuid::uuid4").reads(RANDOM),
        row("ramsey\\uuid\\uuid::uuid7").reads(TIMED).raises(&[(Given(0), "RuntimeException")]),
        row("ramsey\\uuid\\uuidinterface::equals").holds_objects(),
        row("ramsey\\uuid\\uuidinterface::getbytes"),
        row("ramsey\\uuid\\uuidinterface::tostring"),
        row("symfony\\component\\uid\\abstractuid::equals").holds_objects(),
        row("symfony\\component\\uid\\abstractuid::tobase32"),
        row("symfony\\component\\uid\\abstractuid::tobase58"),
        row("symfony\\component\\uid\\abstractuid::tobinary"),
        row("symfony\\component\\uid\\abstractuid::torfc4122"),
        row("symfony\\component\\uid\\abstractuid::tostring"),
        row("symfony\\component\\uid\\niluuid::__construct"),
        row("symfony\\component\\uid\\ulid::__construct").reads(&[(Missing(0), Clock), (Missing(0), Random)]).raises(&[(Given(0), "InvalidArgumentException")]),
        row("symfony\\component\\uid\\ulid::generate").reads(&[(Missing(0), Clock), (Always, Random)]),
        row("symfony\\component\\uid\\uuid::fromstring").raises(INVALID),
        row("symfony\\component\\uid\\uuid::isvalid"),
        row("symfony\\component\\uid\\uuid::torfc4122"),
        row("symfony\\component\\uid\\uuid::v4").reads(RANDOM),
        row("symfony\\component\\uid\\uuid::v7").reads(TIMED),
        row("symfony\\component\\uid\\uuidv4::__construct").reads(&[(Missing(0), Random)]).raises(&[(Given(0), "InvalidArgumentException")]),
        row("symfony\\component\\uid\\uuidv7::__construct")
            .reads(&[(Missing(0), Clock), (Missing(0), Random)])
            .raises(&[(Given(0), "InvalidArgumentException")]),
    ],
};
