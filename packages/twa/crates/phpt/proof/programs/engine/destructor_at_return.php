<?php
class A { function __destruct() { global $g; $g = 5; } } function f() { global $g; $g = 1; $a = new A; return $g; } echo f(); echo $g;
