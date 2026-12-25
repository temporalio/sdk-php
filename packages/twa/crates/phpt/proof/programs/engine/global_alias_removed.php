<?php
function g() { global $v; return $v; } $v = 3; $b = &$v; unset($b); echo $v, g();
