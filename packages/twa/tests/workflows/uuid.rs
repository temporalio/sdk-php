use crate::colour::colours;
use crate::folder::{Folder, failure};
use crate::real_sdk;
use twa::graph::Colour::{self, Green, Red};

const FILES: [(&str, &str); 6] = [
    (
        "vendor/ramsey/uuid/src/functions.php",
        "<?php
namespace Ramsey\\Uuid;

function v1($node = null, ?int $clockSeq = null): string { return ''; }
function v2(int $localDomain): string { return ''; }
function v3($ns, string $name): string { return uniqid(); }
function v4(): string { return ''; }
function v5($ns, string $name): string { return uniqid(); }
function v6($node = null, ?int $clockSeq = null): string { return ''; }
function v7(?\\DateTimeInterface $dateTime = null): string { return ''; }
function v8(string $bytes): string { return uniqid(); }
",
    ),
    (
        "vendor/ramsey/uuid/src/UuidInterface.php",
        "<?php
namespace Ramsey\\Uuid;

interface UuidInterface extends \\JsonSerializable, \\Stringable
{
    public function toString(): string;
    public function equals(?object $other): bool;
    public function getDateTime(): \\DateTimeInterface;
}
",
    ),
    (
        "vendor/ramsey/uuid/src/Uuid.php",
        "<?php
namespace Ramsey\\Uuid;

class Uuid implements UuidInterface
{
    public function __toString(): string { return ini_get('precision'); }
    public function jsonSerialize(): string { return ini_get('precision'); }
    public function toString(): string { return ini_get('precision'); }
    public function equals(?object $other): bool { return time() > 5; }
    public function getDateTime(): \\DateTimeInterface { return new \\DateTimeImmutable(); }
    public static function getFactory(): UuidFactoryInterface { return new UuidFactory(); }
    public static function fromString(string $uuid): UuidInterface { return self::uuid4(); }
    public static function fromBytes(string $bytes): UuidInterface { return self::uuid4(); }
    public static function fromInteger(string $integer): UuidInterface { return self::uuid4(); }
    public static function isValid(string $uuid): bool { return time() > 5; }
    public static function fromDateTime(\\DateTimeInterface $dateTime, $node = null, ?int $clockSeq = null): UuidInterface { return new Uuid(); }
    public static function uuid1($node = null, ?int $clockSeq = null): UuidInterface { return new Uuid(); }
    public static function uuid2(int $localDomain): UuidInterface { return new Uuid(); }
    public static function uuid3($ns, string $name): UuidInterface { return self::uuid4(); }
    public static function uuid4(): UuidInterface { return new Uuid(); }
    public static function uuid5($ns, string $name): UuidInterface { return self::uuid4(); }
    public static function uuid6($node = null, ?int $clockSeq = null): UuidInterface { return new Uuid(); }
    public static function uuid7(?\\DateTimeInterface $dateTime = null): UuidInterface { return new Uuid(); }
    public static function uuid8(string $bytes): UuidInterface { return self::uuid4(); }
}
",
    ),
    (
        "vendor/ramsey/uuid/src/UuidFactory.php",
        "<?php
namespace Ramsey\\Uuid;

interface UuidFactoryInterface { public function uuid4(): UuidInterface; }
class UuidFactory implements UuidFactoryInterface
{
    public function __construct() { ini_get('precision'); }
    public function uuid(string $bytes): UuidInterface { return $this->uuid4(); }
    public function uuid4(): UuidInterface { return new Uuid(); }
    public function uuid5($ns, string $name): UuidInterface { return $this->uuid4(); }
    public function uuid7(?\\DateTimeInterface $dateTime = null): UuidInterface { return new Uuid(); }
}
",
    ),
    (
        "vendor/ramsey/uuid/src/generators.php",
        "<?php
namespace Ramsey\\Uuid\\Generator;

class RandomBytesGenerator { public function generate(int $length): string { return ''; } }
class DefaultNameGenerator { public function generate($ns, string $name): string { return uniqid(); } }
class PeclUuidNameGenerator { public function generate($ns, string $name): string { return uniqid(); } }
",
    ),
    (
        "vendor/ramsey/uuid/src/providers.php",
        "<?php
namespace Ramsey\\Uuid\\Provider\\Node;

class RandomNodeProvider { public function getNode() { return ''; } }
class SystemNodeProvider { public function getNode() { return ''; } }
class StaticNodeProvider { public function getNode() { return uniqid(); } }
",
    ),
];

fn all_are(colour: Colour, lines: &[&str]) {
    let functions = lines.iter().enumerate();
    let functions = functions.map(|(row, line)| {
        format!("function run{row}(UuidInterface $id, UuidFactoryInterface $factory, $date) {{ {line} }}\n")
    });
    let app = format!(
        "<?php
use Ramsey\\Uuid\\{{Uuid, UuidFactory, UuidFactoryInterface, UuidInterface}};
use Ramsey\\Uuid\\Generator\\{{DefaultNameGenerator, PeclUuidNameGenerator, RandomBytesGenerator}};
use Ramsey\\Uuid\\Provider\\Node\\{{RandomNodeProvider, StaticNodeProvider, SystemNodeProvider}};
use function Ramsey\\Uuid\\{{v1, v2, v3, v4, v5, v6, v7, v8}};
class OrderId extends Uuid {{}}
{}",
        functions.collect::<String>()
    );
    let names: Vec<_> = (0..lines.len()).map(|row| format!("run{row}")).collect();
    let names: Vec<_> = names.iter().map(String::as_str).collect();
    let files = [FILES.as_slice(), &[("app.php", app.as_str())]].concat();
    let different = lines.iter().zip(colours(&files, &names));
    let different = different.filter(|(_, found)| *found != Some(colour));
    assert_eq!(different.collect::<Vec<_>>(), []);
}

#[test]
fn a_new_identifier_is_infected_also_with_an_argument() {
    all_are(
        Red,
        &[
            "return Uuid::uuid1();",
            "return Uuid::uuid1('000000000001', 5);",
            "return Uuid::uuid2(0);",
            "return Uuid::uuid4();",
            "return Uuid::uuid4()->toString();",
            "return Uuid::uuid6('000000000001', 5);",
            "return Uuid::uuid7();",
            "return Uuid::uuid7($date);",
            "return OrderId::uuid4();",
            "return v1();",
            "return v2(0);",
            "return v4();",
            "return v6();",
            "return v7($date);",
        ],
    );
}

#[test]
fn a_factory_and_a_generator_make_new_identifiers() {
    all_are(
        Red,
        &[
            "return (new UuidFactory())->uuid4();",
            "return (new UuidFactory())->uuid7($date);",
            "return $factory->uuid4();",
            "return Uuid::getFactory()->uuid4();",
            "return (new RandomBytesGenerator())->generate(16);",
            "return (new RandomNodeProvider())->getNode();",
            "return (new SystemNodeProvider())->getNode();",
        ],
    );
}

#[test]
fn an_identifier_from_given_values_is_clean() {
    all_are(
        Green,
        &[
            "return Uuid::uuid3($id, 'x');",
            "return Uuid::uuid5($id, 'x')->toString();",
            "return Uuid::uuid8('0123456789abcdef');",
            "return Uuid::fromString('x')->toString();",
            "return Uuid::fromBytes('x');",
            "return Uuid::fromInteger('5');",
            "return Uuid::isValid('x');",
            "return OrderId::fromString('x');",
            "return (new UuidFactory())->uuid('0123456789abcdef');",
            "return (new UuidFactory())->uuid5($id, 'x');",
            "return (new DefaultNameGenerator())->generate($id, 'x');",
            "return (new PeclUuidNameGenerator())->generate($id, 'x');",
            "return (new StaticNodeProvider())->getNode();",
            "return v3($id, 'x');",
            "return v5($id, 'x');",
            "return v8('0123456789abcdef');",
        ],
    );
}

#[test]
fn a_method_of_an_identifier_is_clean() {
    all_are(
        Green,
        &[
            "return $id->toString();",
            "return \"order-$id\";",
            "return json_encode(['id' => $id]);",
            "return $id->equals($id);",
            "return $id->getDateTime();",
        ],
    );
}

#[test]
fn an_identifier_from_a_date_is_clean_with_a_node_and_a_sequence() {
    all_are(
        Red,
        &[
            "return Uuid::fromDateTime($date);",
            "return Uuid::fromDateTime($date, '000000000001');",
        ],
    );
    all_are(
        Green,
        &["return Uuid::fromDateTime($date, '000000000001', 5);"],
    );
}

#[test]
fn the_identifier_of_the_sdk_is_infected() {
    real_sdk::all_are(Red, "", &["return Temporal\\Common\\Uuid::v4()"]);
    real_sdk::all_are(Green, "", &["return Temporal\\Common\\Uuid::nil()"]);
}

#[test]
fn the_report_ends_at_the_function_of_the_package() {
    let app = "<?php
#[Temporal\\Workflow\\WorkflowInterface]
class Order {
    #[Temporal\\Workflow\\WorkflowMethod]
    public function run() {
        return $this->id();
    }
    private function id() {
        return Ramsey\\Uuid\\Uuid::uuid7()->toString();
    }
}
";
    let files = [FILES.as_slice(), &[("app.php", app)]].concat();
    let expected = "Order::run is red
    app.php:9 return Ramsey\\Uuid\\Uuid::uuid7()->toString();
        in function Order::id
        calls Ramsey\\Uuid\\Uuid::uuid7
            Ramsey\\Uuid\\Uuid::uuid7 (identifiers)
        app.php:6 calls Order::id
        app.php:9 calls Ramsey\\Uuid\\Uuid::uuid7 (identifiers)

Workflows: 1. Root functions: 1 red, 0 undecided, 0 green. Undecided lines: 0 new, 0 trusted. Red lines: 1 new, 0 trusted. Outdated entries: 0.
";
    assert_eq!(Folder::with(&files).check(), failure(expected));
}
