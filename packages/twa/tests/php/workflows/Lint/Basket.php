<?php

declare(strict_types=1);

namespace App\Lint;

final class Basket
{
    public int $items = 100;

    public function has(int $items): bool
    {
        return $this->items >= $items;
    }
}
