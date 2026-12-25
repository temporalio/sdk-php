<?php

declare(strict_types=1);

namespace App;

use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class TimerWorkflow
{
    private array $names = [];

    #[WorkflowMethod('Timer')]
    public function run(): \Generator
    {
        yield Workflow::timer(1);

        return $this->names;
    }

    #[SignalMethod]
    public function addName(string $name): void
    {
        $this->names[] = $name;
    }
}
