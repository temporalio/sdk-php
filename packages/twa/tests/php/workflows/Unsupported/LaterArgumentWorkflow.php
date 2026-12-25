<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LaterArgumentWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $i = 1;

        return \max($i, $i++);
    }
}
