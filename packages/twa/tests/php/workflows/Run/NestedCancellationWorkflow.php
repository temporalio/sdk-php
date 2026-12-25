<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NestedCancellationWorkflow
{
    #[WorkflowMethod]
    public function run(): \Generator
    {
        try {
            yield Workflow::await(static fn() => false);
        } catch (CanceledFailure $e) {
            $scope = Workflow::async(static fn() => true);

            return $scope->isCancelled();
        }
    }
}
