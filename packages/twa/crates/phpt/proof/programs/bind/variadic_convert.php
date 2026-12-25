<?php
function f(string ...$x) { return $x; } var_dump(f(...[1]));
