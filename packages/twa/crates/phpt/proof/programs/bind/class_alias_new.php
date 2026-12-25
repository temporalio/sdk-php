<?php
class A { function f() { return 7; } } class_alias("A", "B"); $b = new B; echo $b->f(); echo get_class($b);
