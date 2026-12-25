<?php

declare(strict_types=1);

namespace App\Real;

final class OrderRefused extends \RuntimeException
{
    public int $status = 402;

    public function status(): int
    {
        return $this->status;
    }

    public function order(): Order
    {
        return new Order();
    }
}
