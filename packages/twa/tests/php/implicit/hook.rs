use super::check;
use twa::graph::Colour::{Green, PossiblyRed, Red};

const CLASSES: &str = "<?php
class Stamp {
    public int $read { get => time(); }
    public int $written { set { $this->written = time(); } }
    public int $own { get { return $this->own + 1; } set => $value; }
}
class Heir extends Stamp {}
class Base { public int $x = 5; }
class Hooked extends Base { public int $x { get => time(); } }
interface HasTotal { public int $total { get; } }
final class RedTotal implements HasTotal { public int $total { get => time(); } }
final class GreenTotal implements HasTotal { public int $total = 5; }
";

#[test]
fn a_property_with_a_hook_calls_the_hook() {
    let code = "
function redRead(Stamp $o) { return $o->read; }
function redExists(Stamp $o) { return isset($o->read); }
function greenRead(Stamp $o) { return $o->written; }
function redWrite(Stamp $o) { $o->written = 5; }
function greenOwn(Stamp $o) { $o->own = 5; return $o->own; }
function redInherited(Heir $o) { return $o->read; }
function redClosure(Stamp $o) { return (fn() => $o->read)(); }
function redHooked(Hooked $o) { return $o->x; }
function anyBase(Base $o) { return $o->x; }
function both(HasTotal $o) { return $o->total; }
function green(GreenTotal $o) { return $o->total; }
";
    let expected = [
        ("redRead", Red),
        ("redExists", Red),
        ("greenRead", Green),
        ("redWrite", Red),
        ("greenOwn", Green),
        ("redInherited", Red),
        ("redClosure", Red),
        ("redHooked", Red),
        ("anyBase", PossiblyRed),
        ("both", PossiblyRed),
        ("green", Green),
    ];
    check(&format!("{CLASSES}{code}"), &expected);
}
