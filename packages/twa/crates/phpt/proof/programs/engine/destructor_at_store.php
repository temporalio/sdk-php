<?php
class A { function __destruct() { global $g; $g = 5; } } $g = 1; $a = ["x" => new A]; $a["x"] = 2; echo $g; $g = 1; $b = new A; unset($b); echo $g;
