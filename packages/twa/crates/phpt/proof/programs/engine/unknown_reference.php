<?php
function g(&$x, &$y) { $x = 1; $y = 2; return $x; } $o = outside(); g($o->a, $o->a);
