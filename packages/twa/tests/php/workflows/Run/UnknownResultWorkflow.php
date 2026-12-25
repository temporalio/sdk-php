<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnknownResultWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return yield Workflow::sideEffect(static fn(): array => ['sample' => \random_int(1, 1000)]);
    }
}
