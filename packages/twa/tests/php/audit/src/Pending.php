<?php

declare(strict_types=1);

namespace Example;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Pending
{
    #[Workflow\QueryMethod]
    public function clock()
    {
        return time();
    }

    #[WorkflowMethod]
    public function run()
    {
        $pending = Workflow::executeActivity('send', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'int');

        return 1;
    }
}
