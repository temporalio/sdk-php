<?php

declare(strict_types=1);

namespace App\Run;

final class Receipt
{
    public function __construct(
        public string $id,
        public int $amount,
    ) {}
}
