<?php

declare(strict_types=1);

namespace App\OperationNames;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\ChildWorkflowOptions;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ChangedNameWorkflow
{
    private string $step = 'reserve';
    private string $part = 'FirstPart';

    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::executeActivity($this->step, [$this->step], ActivityOptions::new()->withTaskQueue($this->nextStep()));
        yield Workflow::executeActivity($this->step, [$this->step]);
        $child = Workflow::newUntypedChildWorkflowStub($this->part, ChildWorkflowOptions::new()->withTaskQueue($this->nextPart()));
        yield $child->start($child->getChildWorkflowType());
        yield $child->getResult();

        return yield Workflow::executeChildWorkflow($this->part, [$this->part]);
    }

    private function nextStep(): string
    {
        $this->step = 'charge';

        return 'queue';
    }

    private function nextPart(): string
    {
        $this->part = 'SecondPart';

        return 'queue';
    }
}
