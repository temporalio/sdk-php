<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CopiedUnsetWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $items = [0, 1, 2];
        unset($items[2]);
        $copy = $items;
        $copy[] = 'x';

        return $copy;
    }
}
