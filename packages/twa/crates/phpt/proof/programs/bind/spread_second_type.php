<?php
function h(?int $x = null, array $z = null) { return 1; } $a = []; for ($k = 0; $k < 3; $k++) { h(...$a); $a = [1]; }
