<?php

declare(strict_types=1);

namespace App\Lint;

trait LiveClock
{
    public function now(): int
    {
        return time();
    }
}
