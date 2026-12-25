<?php

declare(strict_types=1);

namespace App\Lines;

final readonly class Refund
{
    public function __construct(public int $amount) {}
}
