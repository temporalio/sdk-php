<?php

declare(strict_types=1);

namespace App\Lint;

enum ClockChoice
{
    case First;

    public function now(): int
    {
        return time();
    }

    public static function read(): int
    {
        return time();
    }
}
