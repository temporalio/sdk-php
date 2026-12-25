<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

final class WaitingClone
{
    public function __clone()
    {
        Workflow::timer(1);
    }
}

#[WorkflowInterface]
final class CommandInCloneWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $copy = clone new WaitingClone();

        return 'done';
    }
}
