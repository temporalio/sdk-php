<?php
class A { public B $p; public int $q; } $t = new A; $t->q = 1; $r = &$t->q; try { $t->p = &$r; } catch (Error $e) { echo 1; }
