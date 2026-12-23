<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class StaticClosureThisWorkflow
{
    private int $count = 1;

    #[WorkflowMethod]
    public function run()
    {
        $read = static fn () => $this->count;

        return $read();
    }
}
