<?php

declare(strict_types=1);

namespace App\Products;

use Temporal\Workflow;

final class Deadline
{
    public function __construct(
        private int $seconds,
    ) {}

    public function __invoke(): \Generator
    {
        $seen = $this->seconds;
        $isMoved = yield Workflow::awaitWithTimeout($seen, fn(): bool => $this->seconds !== $seen);
        if ($isMoved) {
            return yield $this();
        }

        return $seen;
    }

    public function move(int $seconds): void
    {
        $this->seconds = $seconds;
    }
}
