<?php
function f(int &$x) { return $x; } $x = 1.0; echo f($x);
