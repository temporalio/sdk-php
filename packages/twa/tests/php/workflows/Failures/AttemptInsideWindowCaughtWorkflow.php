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
final class AttemptInsideWindowCaughtWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $payments = Workflow::newActivityStub(PaymentActivities::class, ActivityOptions::new()->withScheduleToStartTimeout(1)->withStartToCloseTimeout(1)->withScheduleToCloseTimeout(10)->withRetryOptions(RetryOptions::new()->withMaximumAttempts(1)));
        try {
            try {
                return yield $payments->pay(1);
            } catch (ActivityFailure $error) {
                throw $error->getPrevious();
            }
        } catch (TimeoutFailure $failure) {
            return $failure->getTimeoutType() === 3 ? 'bad' : 'other';
        } catch (TemporalFailure) {
            return 'other';
        }
    }
}
