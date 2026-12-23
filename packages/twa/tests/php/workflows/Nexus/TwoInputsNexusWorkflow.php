<?php

declare(strict_types=1);

namespace App\Nexus;

use Temporal\Workflow;
use Temporal\Workflow\NexusOperationOptions;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class TwoInputsNexusWorkflow
{
    #[WorkflowMethod]
    public function run(): \Generator
    {
        $stub = Workflow::newUntypedNexusServiceStub(
            NexusOperationOptions::new()->withEndpoint('greetings')->withService('GreetingService'),
        );
        try {
            return yield $stub->execute('greet', ['Ann', 'Bob'], 'string');
        } catch (\InvalidArgumentException $exception) {
            return $exception->getMessage();
        }
    }
}
