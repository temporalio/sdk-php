<?php

declare(strict_types=1);

namespace App\Constructs;

final class Name implements \Stringable
{
    public function __construct(private readonly string $text) {}

    public function __toString(): string
    {
        return $this->text;
    }
}
