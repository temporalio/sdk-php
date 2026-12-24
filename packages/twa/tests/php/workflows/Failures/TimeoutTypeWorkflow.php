<?php

declare(strict_types=1);

namespace App\Failures;

use Temporal\Activity\ActivityOptions;
use Temporal\Common\RetryOptions;
use Temporal\Exception\Failure\ActivityFailure;
use Temporal\Exception\Failure\TimeoutFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class TimeoutTypeWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $payments = Workflow::newActivityStub(PaymentActivities::class, ActivityOptions::new()->withStartToCloseTimeout(5)->withScheduleToStartTimeout(2)->withScheduleToCloseTimeout(20)->withHeartbeatTimeout(1)->withRetryOptions(RetryOptions::new()->withMaximumAttempts(3)));
        try {
            return yield $payments->pay(1);
        } catch (ActivityFailure $error) {
            $cause = $error->getPrevious();
            if (!$cause instanceof TimeoutFailure) {
                return 'other';
            }

            return match ($cause->getTimeoutType()) {
                1 => 'start to close',
                2 => 'schedule to start',
                3 => 'schedule to close',
                4 => 'heartbeat',
            };
        }
    }
}
