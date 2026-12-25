<?php
class A { public static function b($x) { return $x; } } $f = A::b(...); $g = A::b(...); var_dump($f === $g);
