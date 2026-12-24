<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class OptionFunctionWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::executeActivity('job', [], ActivityOptions::new()->withTaskQueue($this->queue()));
    }

    private function queue(): string
    {
        if (\is_string(config('queue'))) {
            sendsCommand();
        }

        return 'queue';
    }
}

function sendsCommand(): void
{
    Workflow::executeActivity('other');
}
