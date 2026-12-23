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
        $transfer = Workflow::newChildWorkflowStub(TransferWorkflow::class)->send();
        $first = yield $transfer;
        $first->account = 'changed';
        $second = yield $transfer;

        return [$first->account, $second->account, $first === $second];
    }
}
