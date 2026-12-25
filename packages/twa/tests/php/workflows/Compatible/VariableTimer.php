<?php

declare(strict_types=1);

namespace App\Compatible;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;

#[Workflow\WorkflowInterface]
final class VariableTimer
{
    #[Workflow\WorkflowMethod('Flow')]
    public function run(int $delay)
    {
        yield Workflow::timer($delay);
        yield Workflow::executeActivity('a', [1], ActivityOptions::new()->withStartToCloseTimeout(10), 'int');
    }
}
