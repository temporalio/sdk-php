<?php

declare(strict_types=1);

namespace App\Callables;

final class Negation
{
    public function __invoke(int $value): int
    {
        return -$value;
    }
}
