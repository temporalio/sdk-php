<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class KeyOrderWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return yield Workflow::executeActivity('pay', [['x' => 1, 'y' => 2]], ActivityOptions::new()->withStartToCloseTimeout(10), 'array');
    }
}
