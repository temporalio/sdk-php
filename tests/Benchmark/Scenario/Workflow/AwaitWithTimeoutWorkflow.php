<?php

declare(strict_types=1);

namespace Temporal\Tests\Benchmark\Scenario\Workflow;

use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class AwaitWithTimeoutWorkflow
{
    private bool $done = false;

    #[WorkflowMethod]
    public function handle(): \Generator
    {
        return yield Workflow::awaitWithTimeout(3600, fn(): bool => $this->done);
    }

    #[SignalMethod]
    public function finish(): void
    {
        $this->done = true;
    }
}
