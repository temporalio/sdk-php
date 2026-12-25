<?php
class A { function __construct(public readonly int $x) { return null; } } $a = new A(1); try { $a->x = 2; } catch (Error $e) { echo 1; }
