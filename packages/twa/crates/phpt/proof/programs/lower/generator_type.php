<?php
function f(): Generator { yield 1; } foreach (f() as $v) { echo $v; }
