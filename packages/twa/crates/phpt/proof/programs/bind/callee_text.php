<?php
function f($x) { return $x; } function h($x) { return $x; } $u = outside(); $g = $u === 0 ? "f" : "h"; echo $g(3); f(1); h(2);
