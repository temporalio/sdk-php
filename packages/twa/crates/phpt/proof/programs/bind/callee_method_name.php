<?php
class K { public $n = 1; function m() { $this->n = 2; return null; } } $k = new K; $u = outside(); $m = $u === 0 ? "x" : "m"; try { $k->$m(); } catch (Error $e) {} echo $k->n;
