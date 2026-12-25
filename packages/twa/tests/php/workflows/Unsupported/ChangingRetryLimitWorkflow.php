<?php

declare(strict_types=1);

namespace App\Unsupported;

use App\Activities;
use Temporal\Activity\ActivityOptions;
use Temporal\Common\RetryOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ChangingRetryLimitWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $stub = Workflow::newActivityStub(Activities::class, ActivityOptions::new()->withRetryOptions(RetryOptions::new()->withMaximumAttempts(1)));
        $stub = Workflow::newActivityStub(Activities::class, ActivityOptions::new()->withRetryOptions(RetryOptions::new()->withMaximumAttempts(2)));
        yield $stub->validate('A', 'ref', 10);
    }
}
