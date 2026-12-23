<?php

declare(strict_types=1);

namespace Example\Messages;

final class Box
{
    public function __construct(
        public mixed $value,
    ) {}
}
