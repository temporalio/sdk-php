<?php

declare(strict_types=1);

namespace App\Promises;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CancelRequestWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $activity = Workflow::executeActivity('a', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'int');
        $timer = Workflow::timer(5);
        $activity->cancel();
        $timer->then(static fn(): int => 1)->cancel();
        yield $timer;

        return yield $activity;
    }
}
