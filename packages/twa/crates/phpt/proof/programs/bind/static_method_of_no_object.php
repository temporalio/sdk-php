<?php
class C { public static function s() { return 1; } }
$x = outside() ? new C : null; try { echo $x->s(); } catch (Error $e) { echo 2; }
