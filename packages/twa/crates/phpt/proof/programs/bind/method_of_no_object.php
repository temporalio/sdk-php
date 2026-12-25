<?php
class C { public function m() { return 1; } }
$x = outside() ? new C : null; try { echo $x->m(); } catch (Error $e) { echo 2; }
