<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class IssetWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $items = [];
        $index = 0;

        return isset($items[0], $items[++$index]);
    }
}
