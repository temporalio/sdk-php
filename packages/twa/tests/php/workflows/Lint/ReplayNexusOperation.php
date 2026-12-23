<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReplayNexusOperation
{
    #[WorkflowMethod]
    public function run()
    {
        if (Workflow::isReplaying()) {
            Workflow::executeNexusOperation('send');
        }
    }
}
