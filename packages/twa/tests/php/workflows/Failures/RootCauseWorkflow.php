<?php

declare(strict_types=1);

namespace App\Failures;

use Temporal\Activity\ActivityOptions;
use Temporal\Common\RetryOptions;
use Temporal\Exception\Failure\ActivityFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class RootCauseWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $payments = Workflow::newActivityStub(PaymentActivities::class, ActivityOptions::new()->withStartToCloseTimeout(5)->withRetryOptions(RetryOptions::new()->withMaximumAttempts(3)));
        try {
            return yield $payments->pay(1);
        } catch (ActivityFailure $error) {
            $depth = 0;
            $cause = $error;
            while ($cause->getPrevious() !== null) {
                $cause = $cause->getPrevious();
                ++$depth;
            }

            return $depth;
        }
    }
}
