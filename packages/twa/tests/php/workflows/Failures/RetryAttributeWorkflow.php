<?php

declare(strict_types=1);

namespace App\Failures;

use Temporal\Activity\ActivityOptions;
use Temporal\Exception\Failure\ActivityFailure;
use Temporal\Exception\Failure\TimeoutFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class RetryAttributeWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $payments = Workflow::newActivityStub(RetriedPayments::class, ActivityOptions::new()->withStartToCloseTimeout(5));
        try {
            return yield $payments->pay(1);
        } catch (ActivityFailure $error) {
            return $error->getPrevious() instanceof TimeoutFailure ? 'timeout' : 'other';
        }
    }
}
