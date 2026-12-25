<?php
function number(callable|int $x) { return $x; } echo number("5") === 5 ? "number" : "text";
