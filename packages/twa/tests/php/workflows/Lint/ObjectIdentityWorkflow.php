<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ObjectIdentityWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return spl_object_id($this);
    }
}
