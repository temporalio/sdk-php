<?php

declare(strict_types=1);

namespace App\Compatible;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\UpdateMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class RepairedOnChange
{
    private int $count = 0;

    #[WorkflowMethod('Example')]
    public function run()
    {
        yield Workflow::await(fn(): bool => $this->count === 5);
    }

    #[UpdateMethod]
    public function change()
    {
        yield Workflow::executeActivity('gamma', [1], ActivityOptions::new()->withStartToCloseTimeout(10), 'int');
    }
}
