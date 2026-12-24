<?php

declare(strict_types=1);

namespace App\Real;

final class Plan
{
    /**
     * @param list<list<string>> $groups
     */
    public function __construct(
        public array $groups,
    ) {}
}
