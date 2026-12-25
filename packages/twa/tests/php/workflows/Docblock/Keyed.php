<?php

declare(strict_types=1);

namespace App\Docblock;

final readonly class Keyed
{
    /** @param array<string, Line> $items */
    public function __construct(public array $items) {}
}
