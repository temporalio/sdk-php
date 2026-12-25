<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class VersionTwiceWorkflow
{
    #[WorkflowMethod('VersionTwice')]
    public function run()
    {
        yield Workflow::getVersion('first', Workflow::DEFAULT_VERSION, 1);
        yield Workflow::getVersion('second', Workflow::DEFAULT_VERSION, 1);
        yield Workflow::timer(1);
    }
}
