<?php

declare(strict_types=1);

namespace App\Timers;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LaterTaskWorkflow
{
    private string $first = '';

    #[WorkflowMethod('LaterTask')]
    public function run(int $a, int $b)
    {
        $one = Workflow::async(function () use ($a) {
            yield Workflow::timer($a);
            $this->first = $this->first ?: 'a';
        });
        yield Workflow::executeActivity('work', [], ActivityOptions::new()->withStartToCloseTimeout(5));
        yield Workflow::timer($b);
        $this->first = $this->first ?: 'b';
        yield $one;

        return $this->first;
    }
}
