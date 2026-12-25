<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReplayCallback
{
    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::await(static fn(): bool => !Workflow::isReplaying());
    }
}
