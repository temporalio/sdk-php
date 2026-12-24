<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SharedHandlerWorkflow
{
    #[WorkflowMethod('SharedHandler')]
    public function run()
    {
        $this->listen();
        yield Workflow::timer(1);
    }

    private function listen(): void
    {
        $count = 0;
        Workflow::registerSignal('go', function () use (&$count) {
            $count++;
        });
    }
}
