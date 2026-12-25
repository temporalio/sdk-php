<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow;
use Temporal\Workflow\NexusOperationCancellationType;
use Temporal\Workflow\NexusOperationOptions;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NexusCancellationWorkflow
{
    #[WorkflowMethod]
    public function run(bool $abandon): \Generator
    {
        $service = Workflow::newUntypedNexusServiceStub(NexusOperationOptions::new()->withEndpoint('greetings')->withService('Greeting'));
        if ($abandon) {
            $service = Workflow::newUntypedNexusServiceStub(
                NexusOperationOptions::new()
                    ->withEndpoint('greetings')
                    ->withService('Greeting')
                    ->withCancellationType(NexusOperationCancellationType::Abandon),
            );
        }

        return yield $service->execute('hello', ['Ann'], 'string');
    }
}
