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
final class GivenKindWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $payments = Workflow::newActivityStub(PaymentActivities::class, ActivityOptions::new()->withStartToCloseTimeout(5)->withRetryOptions(RetryOptions::new()->withMaximumAttempts(3)));
        try {
            return yield $payments->pay(1);
        } catch (ActivityFailure $error) {
            $cause = $error->getPrevious();
            if ($cause instanceof TimeoutFailure) {
                return "timeout {$cause->getTimeoutType()}";
            }
            if ($cause instanceof ApplicationFailure) {
                $retry = $cause->isNonRetryable() ? 'final' : 'retryable';

                return "{$cause->getOriginalMessage()} {$cause->getType()} $retry";
            }

            return 'other';
        }
    }
}
