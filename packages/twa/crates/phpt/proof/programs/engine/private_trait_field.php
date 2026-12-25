<?php
trait T { private $x = 1; } class A { private $x = 5; function f() { return $this->x; } } class B extends A { use T; } echo (new B)->f();
