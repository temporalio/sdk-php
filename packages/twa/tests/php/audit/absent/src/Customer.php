<?php

declare(strict_types=1);

namespace Example\Absent;

final class Customer
{
    private bool $isConfirmed = false;

    public function __construct(
        public mixed $value,
    ) {}

    public function confirm(): void
    {
        $this->isConfirmed = true;
    }
}
