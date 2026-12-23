<?php

declare(strict_types=1);

namespace App;

use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SignalWorkflow
{
    private array $input = [];
    private bool $exit = false;

    #[WorkflowMethod('Signal')]
    public function greet()
    {
        $result = [];
        while (true) {
            yield Workflow::await(fn() => $this->input !== [] || $this->exit);
            if ($this->input === [] && $this->exit) {
                return $result;
            }
            $name = \array_shift($this->input);
            $result[] = \sprintf('Hello, %s!', $name);
        }
    }

    #[SignalMethod]
    public function addName(string $name): void
    {
        $this->input[] = $name;
    }

    #[SignalMethod]
    public function exit(): void
    {
        $this->exit = true;
    }
}
