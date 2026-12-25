<?php

declare(strict_types=1);

namespace App\Scopes;

use Temporal\Activity\ActivityOptions;
use Temporal\Exception\Failure\ActivityFailure;
use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Workflow;
use Temporal\Workflow\Saga;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SagaOfCancelledRunWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $saga = new Saga();
        try {
            yield Workflow::executeActivity('a', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'int');
            $saga->addCompensation(static fn() => yield Workflow::executeActivity('b', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'int'));
            yield Workflow::timer(5);
        } catch (CanceledFailure | ActivityFailure $e) {
            yield $saga->compensate();
            throw $e;
        }
    }
}
