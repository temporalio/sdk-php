<?php
$k = strlen("abc") > 2 ? 9223372036854775807 : 1; $a = [$k => 1]; try { $a[] = 2; echo 1; } catch (Error $e) { echo "full"; }
