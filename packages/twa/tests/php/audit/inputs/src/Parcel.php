<?php

declare(strict_types=1);

namespace Example\Inputs;

final class Parcel
{
    /**
     * @param list<string> $labels
     */
    public function __construct(
        public array $labels,
    ) {}
}
