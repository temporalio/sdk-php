<?php

declare(strict_types=1);

namespace Example\Messages;

final class Box
{
    private bool $isOpen = false;

    public function __construct(
        public mixed $value,
    ) {}

    public function open(): void
    {
        $this->isOpen = true;
    }
}
