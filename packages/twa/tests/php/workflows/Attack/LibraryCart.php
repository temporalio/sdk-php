<?php

declare(strict_types=1);

namespace App\Attack;

final class LibraryCart
{
    public function __construct(
        public \Carbon\Carbon $day,
    ) {}
}
