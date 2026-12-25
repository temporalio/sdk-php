<?php
function f($a) {} try { f(1, ...["a" => 2]); } catch (Error $e) { echo 1; }
