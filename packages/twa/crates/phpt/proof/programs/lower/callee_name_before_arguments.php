<?php
class C { public function m() { return 1; } public function s() { return 2; } }
$x = new C; $n = 'm'; echo $x->$n($n = 's');
