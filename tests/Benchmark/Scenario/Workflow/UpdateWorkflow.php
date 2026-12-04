<?php

declare(strict_types=1);

namespace Temporal\Tests\Benchmark\Scenario\Workflow;

use Temporal\Workflow;
use Temporal\Workflow\UpdateMethod;
use Temporal\Workflow\UpdateValidatorMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UpdateWorkflow
{
    private array $received = [];

    #[WorkflowMethod]
    public function handle(int $count): \Generator
    {
        yield Workflow::await(fn(): bool => \count($this->received) >= $count);

        return $this->received;
    }

    #[UpdateMethod]
    public function add(string $value): int
    {
        $this->received[] = $value;

        return \count($this->received);
    }

    #[UpdateValidatorMethod(forUpdate: 'add')]
    public function validateAdd(string $value): void
    {
        if ($value === '') {
            throw new \InvalidArgumentException('The value is empty');
        }
    }
}
