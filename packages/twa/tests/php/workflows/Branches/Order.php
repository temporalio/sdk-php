<?php

declare(strict_types=1);

namespace App\Branches;

final class Order
{
    public function __construct(
        public float $total,
    ) {}

    public function discount(): void
    {
        $this->total = $this->total - 1;
    }
}
