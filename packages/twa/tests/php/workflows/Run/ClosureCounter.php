<?php

declare(strict_types=1);

namespace App\Run;

final class ClosureCounter
{
    public function __construct(private int $base)
    {
    }

    public function adder(): \Closure
    {
        return fn (int $value): int => $value + $this->base;
    }
}
