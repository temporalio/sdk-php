<?php

declare(strict_types=1);

namespace App\Real;

final class Order
{
    public bool $isPaid = false;

    public function isPaid(): bool
    {
        return $this->isPaid;
    }
}
