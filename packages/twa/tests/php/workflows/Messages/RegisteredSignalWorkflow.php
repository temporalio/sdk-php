<?php

declare(strict_types=1);

namespace App\Messages;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class RegisteredSignalWorkflow
{
    private array $input = [];
    private bool $exit = false;

    #[WorkflowMethod('Signal')]
    public function greet()
    {
        Workflow::registerSignal('addName', function (string $name): void {
            $this->input[] = $name;
        });
        Workflow::registerSignal('exit', function (): void {
            $this->exit = true;
        });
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
}
