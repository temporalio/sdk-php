<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class AbsentStubArgumentWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        \Vendor\Absent\Log::error(['value' => Workflow::newUntypedActivityStub()]);
    }
}
