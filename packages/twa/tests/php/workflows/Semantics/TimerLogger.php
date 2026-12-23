<?php

declare(strict_types=1);

namespace App\Semantics;

use Psr\Log\NullLogger;
use Temporal\Workflow;

final class TimerLogger extends NullLogger
{
    public function record(): void
    {
        Workflow::timer(1);
    }
}
