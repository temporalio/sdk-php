<?php
class Box { public $items = []; function add($k) { $this->items[$k] = 1; $this->items[] = 2; } }
$b = new Box; $k = strlen("abc") > 2 ? 9223372036854775807 : 1; try { $b->add($k); echo 1; } catch (Error $e) { echo "full"; }
