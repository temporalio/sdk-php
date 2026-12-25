<?php

declare(strict_types=1);

namespace App\Semantics;

final class Weighing
{
    private int $weight = 0;

    public function add(int $weight): int
    {
        return $this->weight + $weight;
    }
}
