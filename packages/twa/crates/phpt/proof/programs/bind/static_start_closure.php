<?php
$f = function () { static $n = 0; return ++$n; }; echo $f(), $f();
