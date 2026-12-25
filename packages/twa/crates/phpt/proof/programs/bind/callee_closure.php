<?php
$v = 1; $f = function () use (&$v) { $v = 2; return null; }; $u = outside(); $g = $u === 0 ? "strlen" : $f; $g(); echo $v;
