<?php
function f(...$y) {} try { f(...["a" => 1, 0 => 2]); } catch (Error $e) { echo 1; }
