<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class InvokeMethod
{
    #[WorkflowMethod]
    public function run()
    {
        return ($this->clock(...))();
    }

    private function clock(): int
    {
        return time();
    }
}
