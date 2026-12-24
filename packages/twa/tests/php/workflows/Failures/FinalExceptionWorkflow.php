<?php

declare(strict_types=1);

namespace App\Failures;

use Temporal\Activity\ActivityOptions;
use Temporal\Common\RetryOptions;
use Temporal\Exception\Failure\ActivityFailure;
use Temporal\Exception\Failure\ApplicationFailure;
use Temporal\Exception\Failure\TimeoutFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class FinalExceptionWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $payments = Workflow::newActivityStub(PaymentActivities::class, ActivityOptions::new()->withStartToCloseTimeout(5)->withRetryOptions(RetryOptions::new()->withNonRetryableExceptions([\DomainException::class])));
        try {
            return yield $payments->pay(1);
        } catch (ActivityFailure $error) {
            $cause = $error->getPrevious();
            if ($cause instanceof TimeoutFailure) {
                return 'timeout';
            }
            if ($cause instanceof ApplicationFailure) {
                return $cause->isNonRetryable() ? 'final' : 'retryable';
            }

            return 'other';
        }
    }
}
