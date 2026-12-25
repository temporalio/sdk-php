<?php

declare(strict_types=1);

namespace App\OperationNames;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class PropertyWorkflow
{
    private string $part = 'FirstPart';

    #[WorkflowMethod]
    public function run()
    {
        yield $this->part();
        $this->part = 'SecondPart';

        return yield $this->part();
    }

    private function part()
    {
        $child = Workflow::newUntypedChildWorkflowStub($this->part);
        yield $child->start($child->getChildWorkflowType());

        return yield $child->getResult();
    }
}
