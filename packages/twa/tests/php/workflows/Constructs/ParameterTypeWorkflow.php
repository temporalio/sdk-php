<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ParameterTypeWorkflow
{


    #[WorkflowMethod('ParameterType')]
    public function run(bool $flag)
    {
        return $this->double($flag ? 1 : null);
    }

    private function double(int $value): int
    {
        return $value * 2;
    }
}
