<?php

declare(strict_types=1);

namespace App\Run;

final class Basket
{
    public function __construct(
        public string $owner,
        public array $items,
    ) {}
}
