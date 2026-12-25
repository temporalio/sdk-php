<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LocalReceiver
{
    #[WorkflowMethod]
    public function run()
    {
        $clock = new CallClock();
        return $clock->read();
    }
}
