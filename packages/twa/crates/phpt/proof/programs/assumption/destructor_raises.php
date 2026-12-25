<?php
class D { function __destruct() { throw new Exception; } } function t() { $d = new D; return 1; } try { t(); } catch (Exception $e) { echo 1; }
