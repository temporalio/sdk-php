<?php

declare(strict_types=1);

namespace App\Defects;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class OperandOrderWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $retries = 0;
        $n = 1;
        $i = 1;
        $j = 1;

        return [$retries + $retries++, $n + ($n = 5), $i . ($i = 2), $j - --$j];
    }
}
