<?php

declare(strict_types=1);

namespace App\Server;

use Temporal\Workflow;
use Temporal\Workflow\ChildWorkflowOptions;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class QuickChildWorkflow
{
    private string $child = 'open';

    #[WorkflowMethod('Lab_QuickChild')]
    public function run(string $taskQueue)
    {
        $child = Workflow::newUntypedChildWorkflowStub('Lab_ManualChild', ChildWorkflowOptions::new()->withTaskQueue($taskQueue));
        $scope = Workflow::async(function () use ($child) {
            yield $child->execute();
            $this->child = 'closed';
        });
        yield $child->getExecution();
        yield Workflow::sideEffect(static fn(): int => 1);
        $seen = $this->child;
        yield $scope;

        return $seen;
    }
}
