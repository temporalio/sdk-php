<?php

declare(strict_types=1);

namespace Example\Pairs;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Approval
{
    private bool $isApproved = false;

    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::await(fn(): bool => $this->isApproved);
        yield Workflow::newUntypedActivityStub(ActivityOptions::new()->withStartToCloseTimeout(5))->execute('ship');
    }

    #[SignalMethod]
    public function approve(\DateTimeImmutable $at): void
    {
        $this->isApproved = true;
    }
}
