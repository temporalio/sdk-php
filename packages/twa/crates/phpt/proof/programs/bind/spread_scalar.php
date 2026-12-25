<?php
function f(...$y) {} try { f(...1); } catch (TypeError $e) { echo 1; }
