<?php
$a = new stdClass; $n = "\0"; try { $a->$n = 1; } catch (Error $e) { echo 1; }
