<?php
class A { private $p = 1; function f() { return $this->p; } } class B extends A { public $p = 2; } echo (new B)->f();
