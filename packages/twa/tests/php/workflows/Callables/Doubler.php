<?php

declare(strict_types=1);

namespace App\Callables;


final class Doubler
{
    private $change;

    public function __construct(?callable $change = null)
    {
        $this->change = $change ?? [self::class, 'twice'];
    }

    public function apply(int $value): int
    {
        return ($this->change)($value);
    }

    private static function twice(int $value): int
    {
        return $value * 2;
    }
}
