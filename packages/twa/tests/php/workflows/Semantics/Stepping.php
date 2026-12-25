<?php

declare(strict_types=1);

namespace App\Semantics;

use Temporal\Workflow;

final class Stepping
{
    public function steps(int $seconds): \Generator
    {
        yield Workflow::timer($seconds);

        return $seconds;
    }

    public function numbers(int $first): \Generator
    {
        yield $first;
        yield $first + 1;
    }
}
