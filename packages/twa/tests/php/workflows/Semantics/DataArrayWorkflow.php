<?php

declare(strict_types=1);

namespace App\Semantics;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class DataArrayWorkflow
{
    private array $values = [1];

    #[WorkflowMethod('DataArray')]
    public function run()
    {
        yield Workflow::timer(1);

        return [$this->values, Workflow::isReplaying()];
    }
}
