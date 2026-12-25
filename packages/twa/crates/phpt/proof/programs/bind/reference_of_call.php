<?php
function f(&$x) { return 1; } function g() { return 2; } set_error_handler(function () { echo 1; return true; }); f(g());
