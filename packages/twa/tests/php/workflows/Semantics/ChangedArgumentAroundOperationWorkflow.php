<?php

declare(strict_types=1);

namespace App\Semantics;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ChangedArgumentAroundOperationWorkflow
{
    #[WorkflowMethod('ChangedArgumentAroundOperation')]
    public function run()
    {
        $i = 1;
        $ignored = $this->id(Workflow::timer($i++)) === null;
        $slept = [$this->id($i++), $this->id(yield Workflow::timer($i++)), $this->id($i)];

        return [$ignored, $slept, $i];
    }

    private function id(mixed $value): mixed
    {
        return $value;
    }
}
