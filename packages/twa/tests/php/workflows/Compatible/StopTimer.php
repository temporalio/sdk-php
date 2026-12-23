<?php

declare(strict_types=1);

namespace App\Compatible;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;

#[Workflow\WorkflowInterface]
final class StopTimer
{
    #[Workflow\WorkflowMethod('Example')]
    public function run()
    {
        $timer = Workflow::async(function () {
            yield Workflow::timer(1);
        });
        $work = Workflow::async(function () {
            yield Workflow::executeActivity('a', [1], ActivityOptions::new()->withStartToCloseTimeout(10), 'int');
        });
        yield Workflow::executeActivity('b', [1], ActivityOptions::new()->withStartToCloseTimeout(10), 'int');
        $timer->cancel();
        $work->cancel();
        yield Workflow::await(fn() => false);
    }
}
