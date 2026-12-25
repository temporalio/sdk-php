<?php

declare(strict_types=1);

namespace App\Limits;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class VersionRangeWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::getVersion('change', 1, 3000000000);
    }
}
