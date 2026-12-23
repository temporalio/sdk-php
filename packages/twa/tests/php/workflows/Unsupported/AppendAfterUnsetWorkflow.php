<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class AppendAfterUnsetWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $items = [1, 2];
        unset($items[1]);
        $items[] = 3;

        return $items;
    }
}
