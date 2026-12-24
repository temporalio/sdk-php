<?php

declare(strict_types=1);

namespace App\Real;

final class BatchResult
{
    public function __construct(
        public int $processed,
        public bool $isLast,
    ) {}
}
