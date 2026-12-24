<?php

declare(strict_types=1);

namespace App\Constructs;

final class Path implements \Stringable
{
    public function __construct(
        private readonly Name $owner,
        private readonly string $file,
    ) {}

    public function __toString(): string
    {
        return "$this->owner/$this->file";
    }
}
