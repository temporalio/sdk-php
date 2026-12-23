<?php

declare(strict_types=1);

namespace App\Lines;

final readonly class Receipt
{
    /** @param list<Line> $lines */
    public function __construct(public int $amount, public array $lines = []) {}
}
