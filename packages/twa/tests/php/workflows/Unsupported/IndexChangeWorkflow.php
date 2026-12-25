<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class IndexChangeWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $index = 0;
        $items = [1, 2, 3];
        $items[$index++] += 1;

        return $index;
    }
}
