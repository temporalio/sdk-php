<?php
function first(&...$x)
{
    $x[0] = 1;
    $x[1] = 2;

    return $x[0];
}
$o = outside();
echo first($o->a, $o->a);
