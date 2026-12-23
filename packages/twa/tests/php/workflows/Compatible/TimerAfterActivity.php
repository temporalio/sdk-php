<?php

declare(strict_types=1);

namespace App\Compatible;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;

#[Workflow\WorkflowInterface]
final class TimerAfterActivity
{
    #[Workflow\WorkflowMethod('Flow')]
    public function run(bool $timeout)
    {
        $activity = Workflow::executeActivity('a', [1], ActivityOptions::new()->withStartToCloseTimeout(10), 'int');
        yield Workflow::timer(0);
        yield $activity;
    }
}
