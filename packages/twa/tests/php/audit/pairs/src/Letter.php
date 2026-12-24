<?php

declare(strict_types=1);

namespace Example\Pairs;

final class Letter
{
    /** @param list<string> $readers */
    public function __construct(
        public string $text,
        public array $readers,
    ) {}
}
