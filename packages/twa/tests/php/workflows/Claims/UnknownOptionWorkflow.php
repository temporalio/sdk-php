<?php

declare(strict_types=1);

namespace App\Claims;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnknownOptionWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::executeActivity(
            'pay',
            [],
            ActivityOptions::new()
                ->withStartToCloseTimeout(config('timeout'))
                ->withTaskQueue(config('queue')),
        );
    }
}
