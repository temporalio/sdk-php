<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NegationWorkflow
{
    #[WorkflowMethod]
    public function run(int $value = -(-9223372036854775807 - 1))
    {
        return $value;
    }
}
