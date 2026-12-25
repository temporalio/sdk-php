<?php
function last($a) {
    foreach ($a as &$b) {
        $b = $b + 1;
    }
    unset($b);
    $b = 5;

    return $a;
}
echo implode(",", last([1, 2])), implode(",", last([3]));
