<?php

declare(strict_types=1);

namespace App\Failures;

use Temporal\Activity\ActivityOptions;
use Temporal\Exception\Failure\ActivityFailure;
use Temporal\Exception\Failure\TemporalFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CauseOfCaughtWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $payments = Workflow::newActivityStub(PaymentActivities::class, ActivityOptions::new()->withStartToCloseTimeout(5)->withScheduleToCloseTimeout(60));
        try {
            try {
                return yield $payments->pay(1);
            } catch (ActivityFailure $error) {
                throw $error->getPrevious();
            }
        } catch (TemporalFailure $failure) {
            return $failure->getPrevious() === null ? 'other' : 'bad';
        }
    }
}
