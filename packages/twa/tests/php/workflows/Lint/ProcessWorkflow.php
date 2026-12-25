<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ProcessWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        exec('ls');

        return `whoami`;
    }
}
