<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Promise;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class PromiseResolveWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        yield Promise::resolve(Workflow::timer(1));
    }
}
