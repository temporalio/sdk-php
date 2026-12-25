<?php

declare(strict_types=1);

namespace App\Dto;

final class Route
{
    /**
     * @param list<string> $stops
     */
    public function __construct(
        public string $id,
        public array $stops,
    ) {}
}
