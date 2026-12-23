<?php

declare(strict_types=1);

namespace App\Nexus;

use Temporal\Workflow\NexusOperationCancellationType;
use Temporal\Workflow\NexusOperationOptions;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class WaitCompletedWorkflow extends CancelledNexus
{
    #[WorkflowMethod]
    public function run(): \Generator
    {
        return yield from $this->call();
    }

    protected function options(): NexusOperationOptions
    {
        return NexusOperationOptions::new()
            ->withEndpoint('greetings')
            ->withCancellationType(NexusOperationCancellationType::WaitCompleted);
    }
}
