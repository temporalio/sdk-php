<?php

declare(strict_types=1);

namespace App\Defects;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class KeyFormWorkflow
{
    private array $seen = [];

    #[SignalMethod]
    public function add(array $value): void
    {
        $this->seen[] = $value;
    }

    #[WorkflowMethod]
    public function run(): \Generator
    {
        $counter = Workflow::newActivityStub(Counter::class, ActivityOptions::new()->withStartToCloseTimeout(5));
        yield Workflow::await(fn () => $this->seen !== []);
        $value = ['x' => 1, 5 => [2, ['y' => 3]], 'z' => []];
        $shifted = [1 => 'a'];
        yield $counter->record([$value, $shifted, $this->seen]);

        return [$value, $shifted, $this->seen];
    }
}
