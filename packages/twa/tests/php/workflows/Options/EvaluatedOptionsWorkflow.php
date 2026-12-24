<?php

declare(strict_types=1);

namespace App\Options;

use Temporal\Activity\ActivityOptions;
use Temporal\Common\RetryOptions;
use Temporal\Common\SideEffectOptions;
use Temporal\Workflow;
use Temporal\Workflow\ChildWorkflowOptions;
use Temporal\Workflow\TimerOptions;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class EvaluatedOptionsWorkflow
{
    private array $marks = [];
    private int $count = 0;

    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::executeActivity(
            'pay',
            [++$this->count, $this->mark('argument')],
            ActivityOptions::new()
                ->withTaskQueue($this->mark('queue'))
                ->withRetryOptions(RetryOptions::new()->withMaximumInterval($this->number('retry')))
                ->withStartToCloseTimeout(++$this->count),
        );
        $stub = Workflow::newUntypedActivityStub(ActivityOptions::new()->withTaskQueue($this->mark('stub')));
        yield Workflow::timer($this->number('duration'), TimerOptions::new()->withSummary($this->mark('timer')));
        yield $stub->execute('ship', [$this->mark('use')]);
        yield Workflow::sideEffect(fn() => $this->marks[0], SideEffectOptions::new()->withSummary($this->mark('side effect')));
        yield Workflow::executeChildWorkflow('Child', [$this->mark('input')], ChildWorkflowOptions::new()->withTaskQueue($this->mark('child')));

        return [$this->count, $this->marks];
    }

    private function mark(string $mark): string
    {
        $this->marks[] = $mark;

        return $mark;
    }

    private function number(string $mark): int
    {
        $this->mark($mark);

        return 5;
    }
}
