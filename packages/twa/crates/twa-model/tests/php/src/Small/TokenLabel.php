<?php

declare(strict_types=1);

namespace Example\Small;

use Temporal\Workflow;
use Temporal\Workflow\NexusOperationOptions;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class TokenLabel
{
    #[WorkflowMethod]
    public function run()
    {
        $stub = Workflow::newUntypedNexusServiceStub(NexusOperationOptions::new()->withEndpoint('greetings')->withService('GreetingService'));
        yield Workflow::timer(1);
        $handle = yield $stub->start('greet', ['Ann'], 'string');
        $token = $handle->getOperationToken();
        $label = 'job ' . $token;
        yield Workflow::timer(1);
        if ($label !== 'job ' . $token) {
            yield Workflow::timer(1);
        }
    }
}
