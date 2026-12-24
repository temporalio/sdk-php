<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;

final class LazyTimer
{
    public function __construct(private readonly \Closure $seconds)
    {
    }

    public function __invoke(): \Generator
    {
        $seconds = ($this->seconds)();
        yield Workflow::timer($seconds);

        return $seconds;
    }
}
