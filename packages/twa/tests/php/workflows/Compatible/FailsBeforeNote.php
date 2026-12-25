<?php

declare(strict_types=1);

namespace App\Compatible;

use Temporal\Activity\ActivityOptions;
use Temporal\Exception\Failure\ApplicationFailure;
use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class FailsBeforeNote
{
    private int $count = 0;

    #[WorkflowMethod('Example')]
    public function run()
    {
        throw new ApplicationFailure('end', 'End', true);
    }

    #[SignalMethod]
    public function note()
    {
        yield Workflow::executeActivity('ship', [], ActivityOptions::new()->withStartToCloseTimeout(5));
        $this->count = 1;
    }
}
