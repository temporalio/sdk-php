<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class DestructorWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $released = new Released();
        $released = null;

        return 'done';
    }
}
