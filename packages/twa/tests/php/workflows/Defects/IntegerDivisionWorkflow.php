<?php

declare(strict_types=1);

namespace App\Defects;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class IntegerDivisionWorkflow
{
    #[WorkflowMethod]
    public function run(int $count): int
    {
        return intdiv(7, $count - 2);
    }
}
