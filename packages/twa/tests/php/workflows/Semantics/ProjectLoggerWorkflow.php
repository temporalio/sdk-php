<?php

declare(strict_types=1);

namespace App\Semantics;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ProjectLoggerWorkflow
{
    #[WorkflowMethod('ProjectLogger')]
    public function run()
    {
        (new TimerLogger())->record();

        return 'done';
    }
}
