<?php
function g() { throw new Exception; } function f() { static $x = g(); } try { f(); } catch (Exception $e) { echo 1; }
