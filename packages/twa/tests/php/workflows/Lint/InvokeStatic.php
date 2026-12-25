<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class InvokeStatic
{
    #[WorkflowMethod]
    public function run()
    {
        $f = CallClock::now(...);
        return $f();
    }
}
