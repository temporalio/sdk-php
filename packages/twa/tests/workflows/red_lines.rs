use crate::folder::{Folder, failure, success};

const ORDER: &str = "<?php
namespace App;

use Lib\\Clock as Watch;

#[\\Temporal\\Workflow\\WorkflowInterface]
final class Order
{
    #[\\Temporal\\Workflow\\WorkflowMethod]
    public function run(array $items, Shop $shop, Watch $watch) {
        $first = $this->key() . $this->key();
        $keys = array_map(fn($item) => $item . \\uniqid(), $items);
        $time = \"it's \\\\ \" . Watch::zone(5);
        $shop->visit();
        return $shop->visit() . $watch->zone(6) . rand();
    }
    private function key() {
        return $this->key() . Registry::$keys . Registry::$keys;
    }
}
";

const SHOP: &str = "<?php
namespace App;

interface Shop { public function visit(); }
final class OpenShop implements Shop { public function visit() { return time(); } }
final class ClosedShop implements Shop { public function visit() { return 0; } }
final class Registry { public static int $keys = 0; }
function add() { Registry::$keys++; }
";

const CLOCK: &str = "<?php
namespace Lib;

class Clock {
    public static function zone(int $zone) { return self::read() + $zone; }
    private static function read() { return time(); }
}
";

const FILES: [(&str, &str); 3] = [
    ("src/Order.php", ORDER),
    ("src/Shop.php", SHOP),
    ("vendor/lib/clock/Clock.php", CLOCK),
];

#[test]
fn a_red_root_shows_each_red_line_one_time() {
    let expected = "App\\Order::run is red
    src/Order.php:13 $time = \"it's \\\\ \" . Watch::zone(5);
        calls Lib\\Clock::zone
            Lib\\Clock::zone
        src/Order.php:13 calls Lib\\Clock::zone
        vendor/lib/clock/Clock.php:5 calls Lib\\Clock::read
        vendor/lib/clock/Clock.php:6 calls time (time)
    src/Order.php:15 return $shop->visit() . $watch->zone(6) . rand();
        calls Lib\\Clock::zone
            Lib\\Clock::zone
        src/Order.php:15 calls Lib\\Clock::zone
        vendor/lib/clock/Clock.php:5 calls Lib\\Clock::read
        vendor/lib/clock/Clock.php:6 calls time (time)
    src/Order.php:15 return $shop->visit() . $watch->zone(6) . rand();
        calls rand
            rand (random numbers)
    src/Order.php:12 $keys = array_map(fn($item) => $item . \\uniqid(), $items);
        in function {closure:App\\Order::run}
        calls uniqid
            uniqid (identifiers)
        src/Order.php:12 calls array_map
        array_map calls {closure:App\\Order::run:12}
        src/Order.php:12 calls uniqid (identifiers)
    src/Order.php:18 return $this->key() . Registry::$keys . Registry::$keys;
        in function App\\Order::key
        calls App\\Registry::$keys
            App\\Registry::$keys (static state)
        count 2
        src/Order.php:11 calls App\\Order::key
        src/Order.php:18 reads App\\Registry::$keys (static state)
    and has undecided lines
    src/Order.php:14 $shop->visit();
        calls App\\Shop::visit
            App\\OpenShop::visit
        src/Order.php:14 calls App\\OpenShop::visit, 1 of 2
        src/Shop.php:5 calls time (time)
    src/Order.php:15 return $shop->visit() . $watch->zone(6) . rand();
        calls App\\Shop::visit
            App\\OpenShop::visit
        src/Order.php:15 calls App\\OpenShop::visit, 1 of 2
        src/Shop.php:5 calls time (time)

Workflows: 1. Root functions: 1 red, 0 undecided, 0 green. Undecided lines: 2 new, 0 trusted. Red lines: 6 new, 0 trusted. Outdated entries: 0.
";
    assert_eq!(Folder::with(&FILES).check(), failure(expected));
}

#[test]
fn the_shown_values_make_an_entry() {
    let folder = Folder::with(&FILES);
    folder.generate();
    let undecided = folder.baseline();
    let by_hand = r#"
[[trusted]]
file = 'src/Order.php'
function = '{closure:App\Order::run}'
line = '$keys = array_map(fn($item) => $item . \uniqid(), $items);'
calls = 'uniqid'
red = ['uniqid']
count = 1

[[trusted]]
file = 'src/Order.php'
function = 'App\Order::run'
line = '''$time = "it's \\ " . Watch::zone(5);'''
calls = 'Lib\Clock::zone'
red = ['Lib\Clock::zone']
count = 1

[[trusted]]
file = 'src/Order.php'
function = 'App\Order::run'
line = 'return $shop->visit() . $watch->zone(6) . rand();'
calls = 'Lib\Clock::zone'
red = ['Lib\Clock::zone']
count = 1

[[trusted]]
file = 'src/Order.php'
function = 'App\Order::run'
line = 'return $shop->visit() . $watch->zone(6) . rand();'
calls = 'rand'
red = ['rand']
count = 1

[[trusted]]
file = 'src/Order.php'
function = 'App\Order::key'
line = 'return $this->key() . Registry::$keys . Registry::$keys;'
calls = 'App\Registry::$keys'
red = ['App\Registry::$keys']
count = 2
"#;
    folder.trust(&format!("{undecided}{by_hand}"));
    let expected = "Workflows: 1. Root functions: 0 red, 0 undecided, 1 green. Undecided lines: 0 new, 2 trusted. Red lines: 0 new, 6 trusted. Outdated entries: 0.
";
    assert_eq!(folder.check(), success(expected));
}

#[test]
fn a_red_line_of_two_roots_is_one_line() {
    let app = "<?php
#[Temporal\\Workflow\\WorkflowInterface]
class Order {
    #[Temporal\\Workflow\\WorkflowMethod]
    public function run() { return key_of(1); }
    #[Temporal\\Workflow\\QueryMethod]
    public function show() { return key_of(2); }
}
function key_of($x) { return uniqid(); }
";
    let line = "    app.php:9 function key_of($x) { return uniqid(); }
        in function key_of
        calls uniqid
            uniqid (identifiers)
";
    let expected = format!(
        "Order::run is red
{line}        app.php:5 calls key_of
        app.php:9 calls uniqid (identifiers)

Order::show is red
{line}        app.php:7 calls key_of
        app.php:9 calls uniqid (identifiers)

Workflows: 1. Root functions: 2 red, 0 undecided, 0 green. Undecided lines: 0 new, 0 trusted. Red lines: 1 new, 0 trusted. Outdated entries: 0.
"
    );
    let folder = Folder::with(&[("app.php", app)]);
    assert_eq!(folder.check(), failure(&expected));
}

#[test]
fn a_red_root_of_a_package_shows_its_path() {
    let package = "<?php
#[Temporal\\Workflow\\WorkflowInterface]
abstract class Base {
    #[Temporal\\Workflow\\WorkflowMethod] public function run() { return $this->id(); }
    private function id() { return uniqid(); }
}
";
    let app = "<?php\nclass Order extends Base {}\n";
    let folder = Folder::with(&[("app.php", app), ("vendor/base/base.php", package)]);
    let expected = "Base::run is red
    vendor/base/base.php:4 calls Base::id
    vendor/base/base.php:5 calls uniqid (identifiers)

Workflows: 1. Root functions: 1 red, 0 undecided, 0 green. Undecided lines: 0 new, 0 trusted. Red lines: 0 new, 0 trusted. Outdated entries: 0.
";
    assert_eq!(folder.check(), failure(expected));
}
