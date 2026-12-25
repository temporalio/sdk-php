<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CopiedObjectWorkflow
{
    #[WorkflowMethod('CopiedObject')]
    public function run()
    {
        yield Workflow::timer(1);
        $first = new Copied(3);
        $second = clone $first;
        $third = clone $second;
        $third->value++;

        return [$first->value, $second->value, $third->value, $first->weight->value, $second->weight === $first->weight];
    }
}
