<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnknownAssignedCallWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $unused = Workflow::getInfo()->searchAttributes['payments']->charge();
        yield Workflow::timer(1);
    }
}
