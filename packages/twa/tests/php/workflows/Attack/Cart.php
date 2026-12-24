<?php

declare(strict_types=1);

namespace App\Attack;

use App\Branches\Order;

final class Cart
{
    public function __construct(
        public Order $order,
    ) {}
}
