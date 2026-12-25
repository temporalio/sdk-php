<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReplayArgument
{
    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::getVersion('change', 0, (int) Workflow::isReplaying());
    }
}
