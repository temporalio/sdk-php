<?php

declare(strict_types=1);

namespace App\Constructs;

final class Counter
{
    public array $names = [];

    public function __construct(public int $count)
    {
    }
}
