<?php

declare(strict_types=1);

namespace App\Failures;

use Temporal\Activity\ActivityOptions;
use Temporal\Common\RetryOptions;
use Temporal\Exception\Failure\TemporalFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class MessageOfCauseWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $payments = Workflow::newActivityStub(PaymentActivities::class, ActivityOptions::new()->withStartToCloseTimeout(2)->withRetryOptions(RetryOptions::new()->withMaximumAttempts(3)));
        try {
            yield $payments->pay(1);
            yield $payments->pay(2);

            return yield $payments->pay(3);
        } catch (TemporalFailure $error) {
            yield $payments->pay(4);
            $cause = $error->getPrevious();

            return $cause instanceof TemporalFailure ? $cause->getOriginalMessage() : 'other';
        }
    }
}
