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
final class TwoCallsWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $first = Workflow::newActivityStub(PaymentActivities::class, ActivityOptions::new()->withStartToCloseTimeout(5)->withRetryOptions(RetryOptions::new()->withMaximumAttempts(1)));
        try {
            yield $first->pay(1);
        } catch (ActivityFailure) {
        }
        $payments = Workflow::newActivityStub(PaymentActivities::class, ActivityOptions::new()->withStartToCloseTimeout(5));
        try {
            return yield $payments->pay(1);
        } catch (ActivityFailure $error) {
            $failure = $error->getPrevious();

            return $failure instanceof TimeoutFailure ? 'bad' : 'other';
        }
    }
}
