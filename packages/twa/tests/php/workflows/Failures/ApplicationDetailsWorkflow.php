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
final class ApplicationDetailsWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $payments = Workflow::newActivityStub(PaymentActivities::class, ActivityOptions::new()->withStartToCloseTimeout(5)->withRetryOptions(RetryOptions::new()->withMaximumAttempts(3)));
        try {
            return yield $payments->pay(1);
        } catch (ActivityFailure $error) {
            $cause = $error->getPrevious();
            if (!$cause instanceof ApplicationFailure) {
                return 'other';
            }
            $rest = [$cause->getNextRetryDelay(), $cause->getApplicationErrorCategory(), $cause->getDetails(), $cause->hasOriginalStackTrace(), $cause->getOriginalStackTrace()];

            return $cause->getDetails()->count() > 0 ? 'details' : 'no details';
        }
    }
}
