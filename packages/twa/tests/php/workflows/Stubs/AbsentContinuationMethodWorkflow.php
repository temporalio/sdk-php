<?php

declare(strict_types=1);

namespace App\Stubs;

use App\ChildWorkflow;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class AbsentContinuationMethodWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return yield Workflow::newContinueAsNewStub(ChildWorkflow::class)->start('Ann');
    }
}
