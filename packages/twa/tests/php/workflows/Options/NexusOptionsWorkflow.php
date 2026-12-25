<?php

declare(strict_types=1);

namespace App\Options;

use Temporal\Workflow;
use Temporal\Workflow\NexusOperationCancellationType;
use Temporal\Workflow\NexusOperationOptions;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NexusOptionsWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $options = NexusOperationOptions::new()
            ->withEndpoint('endpoint')
            ->withService('Service')
            ->withScheduleToCloseTimeout(5)
            ->withScheduleToStartTimeout(5)
            ->withStartToCloseTimeout(5)
            ->withCancellationType(NexusOperationCancellationType::TryCancel)
            ->withSummary('summary');

        return yield Workflow::executeNexusOperation('operation', [], $options, 'int');
    }
}
