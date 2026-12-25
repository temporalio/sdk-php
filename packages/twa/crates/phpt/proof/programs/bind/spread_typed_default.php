<?php
function f(array $y = [1]) {} try { f(...[2]); } catch (TypeError $e) { echo 1; }
