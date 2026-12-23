<?php

declare(strict_types=1);

namespace App\Limits;

use App\Activities;
use Temporal\Activity\ActivityOptions;
use Temporal\Common\RetryOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class AttemptsRangeWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $activities = Workflow::newActivityStub(
            Activities::class,
            ActivityOptions::new()
                ->withStartToCloseTimeout(5)
                ->withRetryOptions(RetryOptions::new()->withMaximumAttempts(3000000000)),
        );
        yield $activities->withdraw('A', 'ref', 10);
    }
}
