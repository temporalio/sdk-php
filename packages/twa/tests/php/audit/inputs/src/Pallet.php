<?php

declare(strict_types=1);

namespace Example\Inputs;

final class Pallet
{
    /**
     * @param list<array{name: string, units: int, note?: ?string}> $boxes
     */
    public function __construct(
        public array $boxes,
    ) {}
}
