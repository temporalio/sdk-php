<?php

declare(strict_types=1);

namespace Example\Inputs;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Rating
{
    #[WorkflowMethod]
    public function run(array $items)
    {
        return yield Workflow::executeActivity('rate', [$items], ActivityOptions::new()->withStartToCloseTimeout(10), Level::class);
    }
}
