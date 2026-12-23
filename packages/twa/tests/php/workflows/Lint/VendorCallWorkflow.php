<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Internal\Support\GarbageCollector;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class VendorCallWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return (new GarbageCollector(10, 60))->check();
    }
}
