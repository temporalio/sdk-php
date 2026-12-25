<?php
function g() { global $v; return $v; } $v = 0; $b = &$v; $t = 5; $b = &$t; echo $v;
