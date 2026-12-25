<?php

declare(strict_types=1);

namespace App\Compatible;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\HandlerUnfinishedPolicy;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class AbandonedBranch
{
    private bool $enabled = false;

    #[WorkflowMethod('Example')]
    public function run()
    {
        yield Workflow::executeActivity('alpha', [1], ActivityOptions::new()->withStartToCloseTimeout(10), 'int');
        if ($this->enabled) {
            yield Workflow::executeActivity('beta', [1], ActivityOptions::new()->withStartToCloseTimeout(10), 'int');
        }
    }

    #[SignalMethod('enable', HandlerUnfinishedPolicy::Abandon)]
    public function enable(): void
    {
        $this->enabled = true;
    }
}
