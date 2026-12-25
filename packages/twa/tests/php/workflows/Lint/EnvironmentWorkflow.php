<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class EnvironmentWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        if (getenv('REGION') === 'eu' && $_ENV['MODE'] === 'slow') {
            yield Workflow::timer(1);
        }
    }
}
