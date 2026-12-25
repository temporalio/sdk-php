<?php
class A { function f() { $a = &$this; $a = 1; return $this; } } var_dump((new A)->f());
