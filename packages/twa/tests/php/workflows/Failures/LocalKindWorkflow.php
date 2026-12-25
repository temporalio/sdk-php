<?php

declare(strict_types=1);

namespace App\Failures;

use Temporal\Activity\LocalActivityOptions;
use Temporal\Exception\Failure\ApplicationFailure;
use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LocalKindWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $payments = Workflow::newActivityStub(LocalPayments::class, LocalActivityOptions::new()->withStartToCloseTimeout(5));
        try {
            return yield $payments->pay(1);
        } catch (ApplicationFailure) {
            return 'other';
        } catch (CanceledFailure) {
            return 'bad';
        }
    }
}
