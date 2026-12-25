<?php

declare(strict_types=1);

namespace App\Stubs;

use App\ChildWorkflow;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SecondChildRunWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $child = Workflow::newChildWorkflowStub(ChildWorkflow::class);
        yield $child->run('Ann');

        return yield $child->run('Bob');
    }
}
