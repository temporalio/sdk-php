<?php

declare(strict_types=1);

namespace App\OperationNames;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class EnumWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        foreach (Part::cases() as $part) {
            yield Workflow::executeChildWorkflow($part->value, [$part->name]);
        }

        return yield Workflow::executeChildWorkflow(Part::Second->value);
    }
}
