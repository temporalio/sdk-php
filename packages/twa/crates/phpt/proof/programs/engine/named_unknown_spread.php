<?php
function f($x = 1) {} try { f(...["a" => 1]); } catch (Error $e) { echo 1; }
