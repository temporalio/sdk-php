<?php

declare(strict_types=1);

namespace App\Nexus;

use Temporal\Workflow;
use Temporal\Workflow\NexusOperationOptions;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class TypedNexusWorkflow
{
    #[WorkflowMethod]
    public function run(): \Generator
    {
        $stub = Workflow::newNexusServiceStub(GreetingService::class, NexusOperationOptions::new()->withEndpoint('greetings'));

        return yield $stub->greet('Ann');
    }
}
