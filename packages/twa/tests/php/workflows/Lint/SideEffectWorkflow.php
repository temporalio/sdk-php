<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SideEffectWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return yield Workflow::sideEffect(static fn(): int => random_int(1, 6));
    }
}
