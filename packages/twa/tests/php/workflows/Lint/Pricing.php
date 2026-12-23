<?php

declare(strict_types=1);

namespace App\Lint;

final class Pricing
{
    public function total(int $amount): int
    {
        return $amount + Tax::rate();
    }
}
