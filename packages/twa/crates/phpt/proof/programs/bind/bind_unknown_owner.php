<?php
class Box { public ?Test $value; } class Test { function __destruct() { global $box; $box->value = null; } } function test($box) { $tmp = new Test; $box->value = &$tmp; var_dump($tmp); } $box = new Box(); $box->value = new Test; test($box);
