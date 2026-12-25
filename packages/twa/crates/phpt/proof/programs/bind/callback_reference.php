<?php
function inc(&$x) { $x++; } $a = 1; $args = [&$a]; call_user_func_array("inc", $args); echo $a;
