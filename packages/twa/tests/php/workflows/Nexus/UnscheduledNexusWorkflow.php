<?php

declare(strict_types=1);

namespace App\Nexus;

use Temporal\Exception\Failure\NexusOperationFailure;
use Temporal\Workflow;
use Temporal\Workflow\NexusOperationOptions;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnscheduledNexusWorkflow
{
    public string $event = '';

    #[WorkflowMethod]
    public function run(): \Generator
    {
        $stub = Workflow::newNexusServiceStub(GreetingService::class, NexusOperationOptions::new()->withEndpoint('greetings'));
        $scope = Workflow::async(function () use ($stub): \Generator {
            try {
                $this->event = yield $stub->greet('Ann');
            } catch (NexusOperationFailure $failure) {
                $this->event = $failure->getPrevious()->getOriginalMessage();
            }
        });
        yield Workflow::sideEffect(static fn(): int => 1);
        $scope->cancel();
        yield Workflow::await(fn(): bool => $this->event !== '');

        return $this->event;
    }
}
