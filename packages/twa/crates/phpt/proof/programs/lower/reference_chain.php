<?php
$z = 1; $x = $y =& $z; $x = 2; echo $z;
