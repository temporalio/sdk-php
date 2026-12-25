<?php

declare(strict_types=1);

namespace Example\Pairs;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Dispute
{
    private ?\DateTimeImmutable $closedAt = null;

    #[WorkflowMethod]
    public function run()
    {
        $activities = Workflow::newUntypedActivityStub(ActivityOptions::new()->withStartToCloseTimeout(5));
        yield $activities->execute('open');
        yield $activities->execute('remind');
        if ($this->closedAt === null) {
            throw new \Error('No date.');
        }
    }

    #[SignalMethod]
    public function close(\DateTimeImmutable $at): void
    {
        $this->closedAt = $at;
    }
}
