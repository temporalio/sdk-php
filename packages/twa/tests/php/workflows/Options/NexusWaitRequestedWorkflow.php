<?php

declare(strict_types=1);

namespace App\Options;

use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Exception\Failure\NexusOperationFailure;
use Temporal\Workflow;
use Temporal\Workflow\NexusOperationCancellationType;
use Temporal\Workflow\NexusOperationOptions;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NexusWaitRequestedWorkflow
{
    #[WorkflowMethod]
    public function run(bool $isLate)
    {
        $scope = Workflow::async(static fn() => yield Workflow::executeNexusOperation(
            'operation',
            [],
            NexusOperationOptions::new()->withEndpoint('endpoint')->withService('Service')->withCancellationType(NexusOperationCancellationType::WaitRequested),
            'int',
        ));
        if ($isLate) {
            yield Workflow::timer(1);
        }
        $scope->cancel();
        try {
            return yield $scope;
        } catch (CanceledFailure | NexusOperationFailure $e) {
            return $e::class;
        }
    }
}
