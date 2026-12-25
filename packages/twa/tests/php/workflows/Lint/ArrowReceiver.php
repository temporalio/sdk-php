<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ArrowReceiver
{
    #[WorkflowMethod]
    public function run()
    {
        return (fn (CallClock $clock) => $clock->read())(new CallClock());
    }
}
