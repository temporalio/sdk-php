<?php
class K { private $n = 1; function m() { $this->n = 2; return null; } function n() { return $this->n; } } $k = new K; $u = outside(); $g = [$k, $u === 0 ? "x" : "m"]; try { $g(); } catch (Error $e) {} echo $k->n();
