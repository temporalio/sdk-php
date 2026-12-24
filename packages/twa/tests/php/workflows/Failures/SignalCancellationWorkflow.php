<?php

declare(strict_types=1);

namespace App\Failures;

use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SignalCancellationWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::await(fn(): bool => $this->done);

        return 'done';
    }

    private bool $done = false;

    #[SignalMethod]
    public function finish(): void
    {
        $this->done = true;
    }

    #[SignalMethod]
    public function fail(): void
    {
        throw new CanceledFailure('by hand');
    }
}
