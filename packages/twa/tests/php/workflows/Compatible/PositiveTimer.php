<?php

declare(strict_types=1);

namespace App\Compatible;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;

#[Workflow\WorkflowInterface]
final class PositiveTimer
{
    #[Workflow\WorkflowMethod('Flow')]
    public function run(bool $timeout)
    {
        if ($timeout) {
            yield Workflow::awaitWithTimeout(1, fn() => false);
        } else {
            yield Workflow::timer(1);
        }
        yield Workflow::executeActivity('a', [1], ActivityOptions::new()->withStartToCloseTimeout(10), 'int');
    }
}
