<?php

declare(strict_types=1);

namespace App\Docblock;

final readonly class Listed
{
    /** @param list<Line> $items */
    public function __construct(public array $items) {}
}
