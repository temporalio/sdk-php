<?php

declare(strict_types=1);

namespace App\Constructs;

interface PlainInterface
{
    public function greet(string $name): string;
}
