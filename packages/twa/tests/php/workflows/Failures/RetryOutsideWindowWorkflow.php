<?php

declare(strict_types=1);

namespace App\Failures;

use Temporal\Activity\ActivityOptions;
use Temporal\Common\RetryOptions;
use Temporal\Exception\Failure\ActivityFailure;
use Temporal\Exception\Failure\ApplicationFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class RetryOutsideWindowWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $payments = Workflow::newActivityStub(PaymentActivities::class, ActivityOptions::new()->withStartToCloseTimeout(5)->withScheduleToCloseTimeout(5)->withRetryOptions(RetryOptions::new()->withInitialInterval(10)));
        try {
            return yield $payments->pay(1);
        } catch (ActivityFailure $error) {
            $failure = $error->getPrevious();

            return $failure instanceof ApplicationFailure && !$failure->isNonRetryable() ? 'bad' : 'other';
        }
    }
}
