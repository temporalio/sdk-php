<?php

declare(strict_types=1);

namespace App\Dto;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnsetWorkflow
{
    #[WorkflowMethod('Unset')]
    public function run(Hidden $hidden)
    {
        return $hidden;
    }
}
