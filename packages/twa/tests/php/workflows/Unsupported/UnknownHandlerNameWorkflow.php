<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnknownHandlerNameWorkflow
{
    #[WorkflowMethod('UnknownHandlerName')]
    public function run()
    {
        $name = Workflow::getInfo()->taskQueue;
        Workflow::registerSignal($name, fn() => null);
        yield Workflow::timer(1);
    }
}
