<?php
function f() { static $x = 1; return $x; } echo f();
