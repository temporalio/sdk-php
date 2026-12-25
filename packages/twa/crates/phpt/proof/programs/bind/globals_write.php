<?php
function f() { $GLOBALS["a"] = 2; return null; } $a = 1; f(); echo $a;
