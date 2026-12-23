<?php

declare(strict_types=1);

namespace App\Lint;

trait Clock
{
    private function stamp(): int
    {
        return hrtime(true);
    }
}
