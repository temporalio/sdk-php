<?php
function f($c) { echo $c; } spl_autoload_register("f"); f(1); class_exists("X");
