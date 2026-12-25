<?php
class D { public $l; function __construct($l) { $this->l = $l; return null; } function __destruct() { $this->l->n = 2; return null; } } $l = new stdClass; $l->n = 1; $d = new D($l); $d = null; echo $l->n;
