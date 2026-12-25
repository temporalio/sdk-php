<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class DefaultFloatWorkflow
{
    #[WorkflowMethod('DefaultFloat')]
    public function run(float $value = 2)
    {
        return $value;
    }
}
