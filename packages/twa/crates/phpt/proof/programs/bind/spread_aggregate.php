<?php
class F implements IteratorAggregate { public $n = 0; function getIterator(): Traversable { $this->n = 1; return (function () { yield 1; })(); } } function t(...$a) { return count($a); } $f = new F; t(...$f); echo $f->n;
