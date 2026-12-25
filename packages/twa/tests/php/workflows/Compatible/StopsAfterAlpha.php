<?php

declare(strict_types=1);

namespace App\Compatible;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class StopsAfterAlpha
{
    private int $count = 0;

    #[WorkflowMethod('Example')]
    public function run()
    {
        yield Workflow::executeActivity('alpha', [1], ActivityOptions::new()->withStartToCloseTimeout(10), 'int');
        Workflow::executeActivity('beta', [1], ActivityOptions::new()->withStartToCloseTimeout(10), 'int');
        intdiv(1, $this->count);
    }
}
