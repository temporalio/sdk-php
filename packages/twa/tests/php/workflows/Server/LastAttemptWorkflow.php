<?php

declare(strict_types=1);

namespace App\Server;

use Temporal\Activity\ActivityOptions;
use Temporal\Common\RetryOptions;
use Temporal\Exception\Failure\ActivityFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LastAttemptWorkflow
{
    #[WorkflowMethod('Lab_LastAttempt')]
    public function run(string $effect)
    {
        $activity = Workflow::newActivityStub(
            LabActivity::class,
            ActivityOptions::new()->withStartToCloseTimeout(1)->withRetryOptions(RetryOptions::new()->withMaximumAttempts(1)),
        );
        try {
            return yield $activity->work(3000, $effect);
        } catch (ActivityFailure $failure) {
            return $failure->getPrevious()->getTimeoutType() === 1 ? 'ActivityFailure' : 'other';
        }
    }
}
