<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CycleCollection
{
    #[WorkflowMethod]
    public function run()
    {
        gc_enable();
        gc_disable();
        return gc_collect_cycles();
    }
}
