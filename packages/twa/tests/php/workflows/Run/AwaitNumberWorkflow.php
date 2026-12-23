<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class AwaitNumberWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $value = yield Workflow::await(fn() => 1);

        return $value === null;
    }
}
