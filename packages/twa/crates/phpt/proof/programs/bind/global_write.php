<?php
function f() { global $a; $a = 2; return null; } $a = 1; f(); echo $a;
