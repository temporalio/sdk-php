<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnaryPlusWorkflow
{
    #[WorkflowMethod('UnaryPlus')]
    public function run(int $count)
    {
        return [+$count, @\count([$count])];
    }
}
