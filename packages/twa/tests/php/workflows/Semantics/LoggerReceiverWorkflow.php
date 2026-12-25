<?php

declare(strict_types=1);

namespace App\Semantics;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LoggerReceiverWorkflow
{
    #[WorkflowMethod('LoggerReceiver')]
    public function run()
    {
        $this->log()->info('start');

        return 'done';
    }

    private function log()
    {
        Workflow::timer(1);

        return Workflow::getLogger();
    }
}
