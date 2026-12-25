<?php

declare(strict_types=1);

namespace App\Compatible;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;

#[Workflow\WorkflowInterface]
final class CaughtNegative
{
    #[Workflow\WorkflowMethod('Flow')]
    public function run(bool $timeout)
    {
        try {
            yield Workflow::timer(-1);
        } catch (\Throwable $error) {
            yield Workflow::executeActivity('a', [1], ActivityOptions::new()->withStartToCloseTimeout(10), 'int');
        }
    }
}
