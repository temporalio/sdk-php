<?php

declare(strict_types=1);

namespace App\Real;

final class Box
{
    public function __construct(
        public string $isHeavy,
    ) {}
}
