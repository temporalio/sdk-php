<?php

declare(strict_types=1);

namespace App\Failures;

use Temporal\Activity\ActivityOptions;
use Temporal\Common\RetryOptions;
use Temporal\Exception\Failure\ActivityFailure;
use Temporal\Exception\Failure\TemporalFailure;
use Temporal\Exception\Failure\TimeoutFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class HeartbeatOverStartCaughtWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $payments = Workflow::newActivityStub(PaymentActivities::class, ActivityOptions::new()->withStartToCloseTimeout(2)->withHeartbeatTimeout(5)->withRetryOptions(RetryOptions::new()->withMaximumAttempts(1)));
        try {
            try {
                return yield $payments->pay(1);
            } catch (ActivityFailure $error) {
                throw $error->getPrevious();
            }
        } catch (TimeoutFailure $failure) {
            return $failure->getTimeoutType() === 4 ? 'bad' : 'other';
        } catch (TemporalFailure) {
            return 'other';
        }
    }
}
