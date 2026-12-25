<?php
$r = outside();
$r = is_array($r) ? $r : [];
try { $r[] = 1; echo 1; } catch (Error $e) { echo 2; }
