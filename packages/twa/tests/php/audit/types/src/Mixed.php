<?php

declare(strict_types=1);

namespace Example\Types;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Mixed
{
    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::executeActivity('pick', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'int');
        yield Workflow::executeActivity('pick', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'bool');

        return 1;
    }
}
