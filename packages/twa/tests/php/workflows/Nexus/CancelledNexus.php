<?php

declare(strict_types=1);

namespace App\Nexus;

use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Exception\Failure\NexusOperationFailure;
use Temporal\Workflow;
use Temporal\Workflow\NexusOperationOptions;

abstract class CancelledNexus
{
    public array $events = [];

    abstract protected function options(): NexusOperationOptions;

    protected function call(): \Generator
    {
        $stub = Workflow::newNexusServiceStub(GreetingService::class, $this->options());
        $scope = Workflow::async(function () use ($stub): \Generator {
            try {
                $this->events[] = yield $stub->greet('Ann');
            } catch (NexusOperationFailure $failure) {
                $this->events[] = $failure->getOriginalMessage();
                $this->events[] = $failure->getPrevious() instanceof CanceledFailure;
            }
        });
        yield Workflow::timer(1);
        $scope->cancel();
        yield Workflow::await(fn(): bool => $this->events !== []);

        return $this->events;
    }
}
