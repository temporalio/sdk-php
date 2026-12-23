<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnknownAwaitWorkflow
{
    #[WorkflowMethod]
    public function run($x)
    {
        yield Workflow::await(fn() => $x);

        return 'done';
    }
}
