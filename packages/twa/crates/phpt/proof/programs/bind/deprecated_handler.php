<?php
#[Deprecated] function f() { return 1; } function h($n) { echo $n; return true; } set_error_handler("h"); f();
