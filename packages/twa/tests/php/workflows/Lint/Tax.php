<?php

declare(strict_types=1);

namespace App\Lint;

final class Tax
{
    public static function rate(): int
    {
        return date('N') === '7' ? 0 : 20;
    }
}
