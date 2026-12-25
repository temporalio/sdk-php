<?php

declare(strict_types=1);

namespace App\Dto;

final class Basket
{
    public function __construct(
        public array $lines,
    ) {}
}
