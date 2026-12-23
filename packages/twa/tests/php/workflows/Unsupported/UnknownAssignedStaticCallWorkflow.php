<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnknownAssignedStaticCallWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $stub = \Acme\Billing\Payments::activities();
        $unused = $stub->charge();
        yield Workflow::timer(1);
    }
}
