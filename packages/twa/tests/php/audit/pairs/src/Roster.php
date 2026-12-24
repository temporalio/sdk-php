<?php

declare(strict_types=1);

namespace Example\Pairs;

final class Roster
{
    /**
     * @param list<string> $readers
     */
    public function __construct(
        public array $readers,
    ) {}
}
