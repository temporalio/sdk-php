<?php

declare(strict_types=1);

namespace App\Timers;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SameTaskWorkflow
{
    private string $first = '';

    #[WorkflowMethod('SameTask')]
    public function run(int $a, int $b)
    {
        $one = Workflow::async(function () use ($a) {
            yield Workflow::timer($a);
            $this->first = $this->first ?: 'a';
        });
        $two = Workflow::async(function () use ($b) {
            yield Workflow::timer($b);
            $this->first = $this->first ?: 'b';
        });
        yield $one;
        yield $two;

        return $this->first;
    }
}
