<?php

declare(strict_types=1);

namespace App\Promises;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CallbackMethodsWorkflow
{
    private int $stored = 0;

    private int $calls = 0;

    #[WorkflowMethod]
    public function run()
    {
        $increment = static fn(int $value): int => $value + 1;
        $value = yield Workflow::executeActivity('a', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'int')->then($increment)->then($this->store(...))->finally($this->count(...))->always($this->count(...));

        return [$value, $this->stored, $this->calls];
    }

    private function store(int $value): int
    {
        $this->stored = $value;

        return $value * 2;
    }

    private function count(): void
    {
        ++$this->calls;
    }
}
