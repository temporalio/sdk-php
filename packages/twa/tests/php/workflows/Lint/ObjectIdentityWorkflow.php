<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ObjectIdentityWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        if (spl_object_id($this) > 100) {
            yield Workflow::timer(1);
        }
    }
}
