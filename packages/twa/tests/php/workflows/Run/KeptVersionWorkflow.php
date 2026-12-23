<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class KeptVersionWorkflow
{
    #[WorkflowMethod('Example')]
    public function run()
    {
        yield Workflow::getVersion('swap', Workflow::DEFAULT_VERSION, 1);
        return yield Workflow::getVersion('swap', Workflow::DEFAULT_VERSION, 2);
    }
}
