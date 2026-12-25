<?php

declare(strict_types=1);

namespace Example;

final class Clock
{
    public static function now(): int
    {
        return time();
    }
}
