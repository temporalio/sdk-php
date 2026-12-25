<?php

declare(strict_types=1);

namespace App\Lint;

enum Selection: string
{
    case Clock = 'clock';
    case Fixed = 'fixed';

    public function read(): int
    {
        return match ($this) {
            self::Clock => time(),
            self::Fixed => 0,
        };
    }
}
