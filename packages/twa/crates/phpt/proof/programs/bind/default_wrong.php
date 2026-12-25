<?php
function f(array $x = X) { return 1; } const X = 5; try { f(); } catch (TypeError $e) { echo 1; }
