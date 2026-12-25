<?php

declare(strict_types=1);

namespace App\Constructs;

final class Label
{
    public function __construct(private string $name) {}

    public function label(): string
    {
        return $this->name;
    }
}
