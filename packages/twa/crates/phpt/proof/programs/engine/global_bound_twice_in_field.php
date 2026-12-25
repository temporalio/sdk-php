<?php
class A { public $p; } function g() { global $v; return $v; } $v = 3; $t = 5; $a = new A; $a->p = &$v; $a->p = &$t; echo $v, g(), $a->p;
