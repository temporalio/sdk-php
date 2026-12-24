<?php

declare(strict_types=1);

namespace App\Real;

final class Crate
{
    public function __construct(
        public bool $isHeavy,
    ) {}
}
