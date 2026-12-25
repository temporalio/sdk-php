<?php

declare(strict_types=1);

namespace Example\Small;

use Temporal\Workflow;
use Temporal\Workflow\NexusOperationOptions;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class EndlessNexus
{
    #[WorkflowMethod]
    public function run()
    {
        $stub = Workflow::newUntypedNexusServiceStub(NexusOperationOptions::new()->withEndpoint('greetings')->withService('GreetingService'));
        while (true) {
            yield $stub->execute('greet', ['Ann'], 'string');
        }
    }
}
