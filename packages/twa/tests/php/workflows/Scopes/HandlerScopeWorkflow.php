<?php

declare(strict_types=1);

namespace App\Scopes;

use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Workflow;
use Temporal\Workflow\CancellationScopeInterface;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class HandlerScopeWorkflow
{
    private string $done = '';

    private ?CancellationScopeInterface $scope = null;

    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::await(fn(): bool => $this->done !== '');

        return [$this->done, $this->scope?->isCancelled()];
    }

    #[SignalMethod]
    public function work()
    {
        $this->scope = Workflow::async(static fn() => yield Workflow::timer(5));
        try {
            yield $this->scope;
            $this->done = 'finished';
        } catch (CanceledFailure) {
            $this->done = 'cancelled';
        }
    }

    #[SignalMethod]
    public function stop(): void
    {
        $this->scope?->cancel();
    }
}
