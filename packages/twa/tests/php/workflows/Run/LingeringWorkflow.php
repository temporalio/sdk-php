<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LingeringWorkflow
{
    #[WorkflowMethod('Lingering')]
    public function run()
    {
        \register_shutdown_function(static fn() => \sleep(3600));
        yield Workflow::timer(1);

        return 1;
    }
}
