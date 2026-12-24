<?php

declare(strict_types=1);

namespace App\Semantics;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ChangedArgumentInConditionWorkflow
{
    private int $received = 0;

    #[WorkflowMethod('ChangedArgumentInCondition')]
    public function run()
    {
        $limit = 1;
        yield Workflow::await(function () use ($limit) {
            $before = $this->id($limit++);

            return $this->received === $this->id($limit) - $this->id($before--) + $before + 1;
        });
        yield Workflow::await(fn() => $this->received + $this->id($limit++) === $this->id($limit) + 1);

        return [$this->received, $limit];
    }

    #[Workflow\SignalMethod]
    public function receive(): void
    {
        $this->received++;
    }

    private function id(int $value): int
    {
        return $value;
    }
}
