<?php

declare(strict_types=1);

namespace App\Defects;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ImplodeWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return [(string) 5, (string) null, (string) true . ',' . (string) false, \strval(null), 1 . '-' . 'a'];
    }
}
