<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReplaySwitch
{
    #[WorkflowMethod]
    public function run()
    {
        switch (Workflow::isReplaying()) {
            case true:
                yield Workflow::timer(1);
        }
    }
}
