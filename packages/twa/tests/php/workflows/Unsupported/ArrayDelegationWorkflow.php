<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ArrayDelegationWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $steps = yield from $this->steps();

        return $steps;
    }

    private function steps(): array
    {
        return [1, 2];
    }
}
