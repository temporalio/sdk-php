<?php

declare(strict_types=1);

namespace App\Dto;

final class Envelope
{
    public function __construct(
        public mixed $value,
    ) {}
}
