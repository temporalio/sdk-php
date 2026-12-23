<?php

declare(strict_types=1);

namespace Example\World;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\UpdateMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Approval
{
    private bool $approved = false;

    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::await(fn() => $this->approved);

        return 1;
    }

    #[UpdateMethod]
    public function approve()
    {
        $trips = Workflow::newActivityStub(Trips::class, ActivityOptions::new()->withStartToCloseTimeout(10));
        yield $trips->approve();
        $this->approved = true;

        return 1;
    }
}
