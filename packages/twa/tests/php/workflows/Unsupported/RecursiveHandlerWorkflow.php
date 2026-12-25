<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class RecursiveHandlerWorkflow
{
    #[WorkflowMethod('RecursiveHandler')]
    public function run()
    {
        $this->go();
        yield Workflow::timer(1);
    }

    private function go(): void
    {
        Workflow::registerSignal('go', $this->go(...));
    }
}
