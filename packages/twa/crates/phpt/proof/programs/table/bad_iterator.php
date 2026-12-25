<?php
class F implements IteratorAggregate { #[ReturnTypeWillChange] function getIterator() { return null; } } function t($c) { try { foreach (new $c as $v) {} } catch (Exception $e) { echo 1; } } t("F"); t("stdClass");
