<?php

declare(strict_types=1);

namespace Temporal\Tests\Benchmark\Scenario\Workflow;

use Temporal\Workflow;
use Temporal\Workflow\QueryMethod;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SignalWorkflow
{
    private array $received = [];

    #[WorkflowMethod]
    public function handle(int $count): \Generator
    {
        yield Workflow::await(fn(): bool => \count($this->received) >= $count);

        return $this->received;
    }

    #[SignalMethod]
    public function add(string $value): void
    {
        $this->received[] = $value;
    }

    #[QueryMethod]
    public function received(): int
    {
        return \count($this->received);
    }
}
