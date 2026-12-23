<?php

declare(strict_types=1);

namespace App\Nexus;

use Temporal\Workflow;
use Temporal\Workflow\NexusOperationOptions;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class StartedNexusWorkflow
{
    #[WorkflowMethod]
    public function run(): \Generator
    {
        $stub = Workflow::newUntypedNexusServiceStub(
            NexusOperationOptions::new()->withEndpoint('greetings')->withService('GreetingService'),
        );
        $handle = yield $stub->start('greet', ['Ann'], 'string');
        $greeting = yield $handle->getResult();

        return [$handle->getOperationToken(), $greeting];
    }
}
