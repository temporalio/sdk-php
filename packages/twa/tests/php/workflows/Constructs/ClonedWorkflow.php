<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ClonedWorkflow
{
    #[WorkflowMethod('Cloned')]
    public function run()
    {
                $first = new Counter(1);
                $first->names[] = 'a';
                $second = clone $first;
                $second->count++;
                $second->names[] = 'b';
                yield Workflow::timer(1);

                return [$first->count, $second->count, $first->names, $second->names, $first === $second];
    }
}
