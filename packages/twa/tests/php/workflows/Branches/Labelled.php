<?php

declare(strict_types=1);

namespace App\Branches;

final class Labelled
{
    public function __construct(
        private string $label,
    ) {}

    public function label(): string
    {
        return $this->label;
    }
}
