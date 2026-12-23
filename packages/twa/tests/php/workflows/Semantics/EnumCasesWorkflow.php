<?php

declare(strict_types=1);

namespace App\Semantics;

use App\Dto\Priority;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class EnumCasesWorkflow
{
    #[WorkflowMethod]
    public function run(): \Generator
    {
        $sent = [];
        foreach (Priority::cases() as $priority) {
            $sent[] = $priority->value;
            yield Workflow::timer(1);
        }

        return $sent;
    }
}
