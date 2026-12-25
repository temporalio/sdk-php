<?php

declare(strict_types=1);

namespace App\Callables;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class RecordedMethodWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return [yield Workflow::sideEffect([$this, 'size']), yield Workflow::sideEffect($this->size(...))];
    }

    public function size(): int
    {
        return 3;
    }
}
