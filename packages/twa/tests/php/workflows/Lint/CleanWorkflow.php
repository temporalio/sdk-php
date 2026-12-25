<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CleanWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::timer(10);

        return [Workflow::now(), Workflow::uuid7()];
    }
}
