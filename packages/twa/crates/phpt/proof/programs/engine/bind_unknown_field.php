<?php
$o = new stdClass; $y = 2; $o->{outside() ? "a" : "b"} = &$y; $o->a = 1; echo $y;
