<?php

declare(strict_types=1);

namespace App\Nexus;

use Temporal\Exception\Failure\NexusOperationFailure;
use Temporal\Workflow;
use Temporal\Workflow\NexusOperationCancellationType;
use Temporal\Workflow\NexusOperationOptions;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class AbandonedStartWorkflow
{
    public array $events = [];

    #[WorkflowMethod]
    public function run(): \Generator
    {
        $stub = Workflow::newUntypedNexusServiceStub(
            NexusOperationOptions::new()
                ->withEndpoint('greetings')
                ->withService('GreetingService')
                ->withCancellationType(NexusOperationCancellationType::Abandon),
        );
        $scope = Workflow::async(function () use ($stub): \Generator {
            try {
                yield $stub->start('greet', ['Ann'], 'string');
                $this->events[] = 'started';
            } catch (NexusOperationFailure) {
                $this->events[] = 'failed';
            }
        });
        yield Workflow::timer(1);
        $scope->cancel();
        yield Workflow::timer(1);
        $this->events[] = 'timer';
        yield $scope;
    }
}
