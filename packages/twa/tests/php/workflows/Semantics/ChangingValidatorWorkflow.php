<?php

declare(strict_types=1);

namespace App\Semantics;

use Temporal\Workflow;
use Temporal\Workflow\UpdateMethod;
use Temporal\Workflow\UpdateValidatorMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ChangingValidatorWorkflow
{
    #[WorkflowMethod('ChangingValidator')]
    public function run()
    {
        yield Workflow::await(fn() => false);
    }

    #[UpdateMethod]
    public function change(): void {}

    #[UpdateValidatorMethod('change')]
    public function validateChange(): void
    {
        Workflow::timer(1);
    }
}
