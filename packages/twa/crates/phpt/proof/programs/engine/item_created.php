<?php
try { $a["x"]->b = 2; } catch (Error $e) { echo count($a), $a["x"] === null ? 1 : 2; }
