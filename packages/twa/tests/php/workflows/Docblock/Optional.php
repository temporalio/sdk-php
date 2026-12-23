<?php

declare(strict_types=1);

namespace App\Docblock;

final readonly class Optional
{
    /** @param list<Line>|null $items */
    public function __construct(public ?array $items) {}
}
