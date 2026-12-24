<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

final class ForeignHandler
{
    public function go(): void {}
}

#[WorkflowInterface]
final class ForeignHandlerWorkflow
{
    #[WorkflowMethod('ForeignHandler')]
    public function run()
    {
        $handler = new ForeignHandler();
        Workflow::registerSignal('go', $handler->go(...));
        yield Workflow::timer(1);
    }
}
