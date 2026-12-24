<?php

declare(strict_types=1);

if (! function_exists('config')) {
    function config(string $key): mixed
    {
        return $key;
    }
}
