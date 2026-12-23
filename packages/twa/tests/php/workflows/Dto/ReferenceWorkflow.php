<?php

declare(strict_types=1);

namespace App\Dto;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReferenceWorkflow
{
    #[WorkflowMethod('Reference')]
    public function run(Reference $reference)
    {
        if ($reference->id === 'r-1') {
            yield Workflow::timer(1);
        }

        return [$reference->id, $reference->flag];
    }
}
