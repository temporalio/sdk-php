<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NewReceiver
{
    #[WorkflowMethod]
    public function run()
    {
        return (new CallClock())->read();
    }
}
