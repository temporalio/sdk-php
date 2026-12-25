<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow;
use Temporal\Workflow\NexusOperationOptions;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NexusStubWorkflow
{
    #[WorkflowMethod]
    public function run(string $endpoint): \Generator
    {
        $service = Workflow::newUntypedNexusServiceStub(NexusOperationOptions::new()->withEndpoint($endpoint)->withService('Greeting'));

        return yield $service->execute('hello', ['Ann'], 'string');
    }
}
