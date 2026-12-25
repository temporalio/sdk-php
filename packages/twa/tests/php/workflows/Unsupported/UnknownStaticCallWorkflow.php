<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnknownStaticCallWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        \Acme\Billing\Payments::charge();

        return 'charged';
    }
}
