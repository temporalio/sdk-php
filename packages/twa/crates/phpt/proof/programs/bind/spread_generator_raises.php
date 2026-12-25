<?php
function g() { yield 1; throw new Exception; } function t(...$a) {} try { t(...g()); } catch (Exception $e) { echo 1; }
