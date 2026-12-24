<?php

declare(strict_types=1);

namespace App\Constructs;

final class Greeting
{
    public function __construct(
        public string $prefix = 'Hello',
        public int $size = 3,
    ) {}
}
