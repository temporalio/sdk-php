<?php

declare(strict_types=1);

namespace App\Constructs;

final class Copied
{
    public Weight $weight;

    public function __construct(public int $value)
    {
        $this->weight = new Weight($value);
    }

    public function __clone(): void
    {
        $this->value += 10;
        $this->weight = new Weight($this->value);
    }
}
