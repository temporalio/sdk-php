<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class MethodCallableWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::async($this->refund(...));
    }

    public function refund()
    {
        return Workflow::getInfo()->searchAttributes['refund'];
    }
}
