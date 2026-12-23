<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnknownFunctionCallWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $payments = \payments();
        $payments->charge();

        return 'charged';
    }
}
