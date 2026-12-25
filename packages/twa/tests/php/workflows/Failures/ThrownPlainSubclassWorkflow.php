<?php

declare(strict_types=1);

namespace App\Failures;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ThrownPlainSubclassWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        throw new LimitFailure('no', 'Limit', true);
    }
}
