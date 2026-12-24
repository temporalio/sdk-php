<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReplayLogContext
{
    #[WorkflowMethod]
    public function run()
    {
        Workflow::getLogger()->info('started', ['replay' => Workflow::isReplaying()]);
    }
}
