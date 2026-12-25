<?php

declare(strict_types=1);

namespace App\Timers;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class OptionalLengthWorkflow
{
    #[WorkflowMethod]
    public function run(?int $seconds)
    {
        yield Workflow::timer($seconds);

        return yield Workflow::awaitWithTimeout($seconds, static fn(): bool => false);
    }
}
