<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ConditionReturnWorkflow
{
    private ?int $count = null;

    #[WorkflowMethod]
    public function run(bool $flag)
    {
        yield Workflow::await(fn () => $this->count() > 1);

        return 1;
    }

    private function count(): int
    {
        return $this->count;
    }
}
