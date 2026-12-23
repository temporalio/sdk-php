<?php

declare(strict_types=1);

namespace App\Nexus;

use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Workflow;
use Temporal\Workflow\NexusOperationCancellationType;
use Temporal\Workflow\NexusOperationOptions;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CancelledScopeWorkflow
{
    public string $event = '';

    #[WorkflowMethod]
    public function run(): \Generator
    {
        $stub = Workflow::newNexusServiceStub(
            GreetingService::class,
            NexusOperationOptions::new()
                ->withEndpoint('greetings')
                ->withCancellationType(NexusOperationCancellationType::Abandon),
        );
        $scope = Workflow::async(function () use ($stub): \Generator {
            try {
                yield Workflow::timer(1);
            } catch (CanceledFailure) {
            }
            try {
                $this->event = yield $stub->greet('Ann');
            } catch (CanceledFailure $failure) {
                $this->event = $failure->getOriginalMessage();
            }
        });
        yield Workflow::sideEffect(static fn(): int => 1);
        $scope->cancel();
        yield Workflow::await(fn(): bool => $this->event !== '');

        return $this->event;
    }
}
