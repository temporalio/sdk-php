<?php

declare(strict_types=1);

namespace App\Docblock;

use Temporal\Workflow;

final class Delay
{
    public function __construct(private int $seconds) {}

    public function __invoke()
    {
        yield Workflow::timer($this->seconds);

        return $this->seconds;
    }
}
