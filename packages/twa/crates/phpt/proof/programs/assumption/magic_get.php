<?php
class A { public $x = 1; function __get($n) { return 5; } } $a = new A; unset($a->x); echo $a->x;
