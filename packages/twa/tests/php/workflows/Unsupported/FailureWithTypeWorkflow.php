<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class FailureWithTypeWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        throw new \Temporal\Exception\Failure\ApplicationFailure('oops', 'Oops');
    }
}
