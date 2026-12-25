<?php

declare(strict_types=1);

namespace App\Defects;

final class Pricing
{
    private const RATE = 3;

    public static function price(int $base, int $rate = self::RATE): int
    {
        return $base * $rate;
    }
}
