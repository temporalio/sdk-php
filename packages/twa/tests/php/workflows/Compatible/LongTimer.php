<?php

declare(strict_types=1);

namespace App\Compatible;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;

#[Workflow\WorkflowInterface]
final class LongTimer
{
    #[Workflow\WorkflowMethod('Flow')]
    public function run(bool $timeout)
    {
        if ($timeout) {
            yield Workflow::awaitWithTimeout(5, fn() => false);
        } else {
            yield Workflow::timer(5);
        }
        yield Workflow::executeActivity('a', [1], ActivityOptions::new()->withStartToCloseTimeout(10), 'int');
    }
}
