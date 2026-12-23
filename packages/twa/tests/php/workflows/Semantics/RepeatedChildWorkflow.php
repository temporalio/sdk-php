<?php

declare(strict_types=1);

namespace App\Semantics;

use App\ChildWorkflow;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class RepeatedChildWorkflow
{
    #[WorkflowMethod('RepeatedChild')]
    public function run()
    {
        $child = Workflow::newChildWorkflowStub(ChildWorkflow::class);
        yield $child->run('A');

        try {
            yield $child->run('B');
        } catch (\LogicException $e) {
            return 'repeated';
        }
    }
}
