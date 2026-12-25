<?php
class A { public int $x = 0; } $a = new A; try { $a->x = "b"; } catch (TypeError $e) { echo 1; }
