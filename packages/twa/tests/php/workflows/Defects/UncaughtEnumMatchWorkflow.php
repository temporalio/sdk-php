<?php

declare(strict_types=1);

namespace App\Defects;

use App\Semantics\Size;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UncaughtEnumMatchWorkflow
{
    #[WorkflowMethod]
    public function run(Size $size)
    {
        yield Workflow::timer(1);

        return match ($size) {
            Size::Small => 'small',
        };
    }
}
