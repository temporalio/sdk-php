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
final class SameAnswerWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $payments = Workflow::newActivityStub(PaymentActivities::class, ActivityOptions::new()->withStartToCloseTimeout(5)->withRetryOptions(RetryOptions::new()->withMaximumAttempts(3)));
        try {
            return yield $payments->pay(1);
        } catch (ActivityFailure $error) {
            $first = match (true) {
                $error->getPrevious() instanceof TimeoutFailure => 'timeout',
                $error->getPrevious() instanceof ApplicationFailure => 'application',
                default => 'other',
            };
            $cause = $error->getPrevious();
            $second = $cause::class === TimeoutFailure::class ? 'timeout' : 'other';
            $third = $cause instanceof ApplicationFailure ? 'application' : 'other';

            return "$first $second $third";
        }
    }
}
