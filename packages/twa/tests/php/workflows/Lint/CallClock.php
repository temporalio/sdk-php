<?php

declare(strict_types=1);

namespace App\Lint;

final class CallClock
{
    public static function now(): int
    {
        return time();
    }

    public function read(): int
    {
        return time();
    }
}
