<?php
$b = []; foreach ([1, 9223372036854775807] as $k) { $b[$k] = 1; } try { $b[] = 2; echo 1; } catch (Error $e) { echo "full"; }
