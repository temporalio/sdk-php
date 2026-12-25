<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ForeachConfigWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $count = 0;
        foreach (config('nodes') as $node) {
            $count++;
        }

        return $count;
    }
}
