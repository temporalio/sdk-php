<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ExitWorkflow
{
    #[WorkflowMethod]
    public function run(int $code)
    {
        yield Workflow::timer(1);
        exit($code);
    }
}
