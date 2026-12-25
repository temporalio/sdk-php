<?php

declare(strict_types=1);

namespace App\Identity;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ChildResultWorkflow
{
    #[WorkflowMethod]
    public function run(): \Generator
    {
        $revision = Workflow::newChildWorkflowStub(RevisionWorkflow::class)->send();
        $first = yield $revision;
        $first->account = 'changed';
        $second = yield $revision;

        return [$first->account, $second->account, $first === $second];
    }
}
