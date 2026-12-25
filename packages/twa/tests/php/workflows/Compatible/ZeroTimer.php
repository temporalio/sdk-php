<?php

declare(strict_types=1);

namespace App\Compatible;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;

#[Workflow\WorkflowInterface]
final class ZeroTimer
{
    #[Workflow\WorkflowMethod('Flow')]
    public function run(bool $timeout)
    {
        if ($timeout) {
            yield Workflow::awaitWithTimeout(0, fn() => false);
        } else {
            yield Workflow::timer(0);
        }
        yield Workflow::executeActivity('a', [1], ActivityOptions::new()->withStartToCloseTimeout(10), 'int');
    }
}
