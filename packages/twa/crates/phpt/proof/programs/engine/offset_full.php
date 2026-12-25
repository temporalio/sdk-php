<?php
try { $a = [PHP_INT_MAX => 1]; $a[] = 2; } catch (Error $e) { echo 1; }
