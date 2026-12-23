<?php

declare(strict_types=1);

namespace App\Nexus;

use Temporal\Promise;
use Temporal\Workflow;
use Temporal\Workflow\NexusOperationOptions;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class FirstNexusWorkflow
{
    #[WorkflowMethod]
    public function run(): \Generator
    {
        $stub = Workflow::newNexusServiceStub(WelcomeService::class, NexusOperationOptions::new()->withEndpoint('greetings'));
        $first = yield Promise::any([$stub->greet('Ann'), $stub->greet('Bob')]);

        return $first->text;
    }
}
