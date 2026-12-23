<?php

declare(strict_types=1);

namespace App\Lint;

trait FixedClock
{
    public function now(): int
    {
        return 0;
    }
}
