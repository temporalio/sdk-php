<?php
function f(callable $p) {} try { f(1); } catch (TypeError $e) { echo 1; }
