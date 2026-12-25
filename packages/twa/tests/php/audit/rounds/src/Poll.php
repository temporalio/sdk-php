<?php

declare(strict_types=1);

namespace Example\Rounds;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Poll
{
    #[WorkflowMethod]
    public function run(): \Generator
    {
        while (!yield Workflow::executeActivity('isReady', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'bool')) {
            yield Workflow::timer(60);
        }
    }
}
