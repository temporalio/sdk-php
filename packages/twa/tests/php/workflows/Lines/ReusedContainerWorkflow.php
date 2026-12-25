<?php

declare(strict_types=1);

namespace App\Lines;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReusedContainerWorkflow
{
    #[WorkflowMethod('ReusedContainer')]
    public function run()
    {
        $item = new Box();
        $first = $item->size;
        $item = new Crate();

        return $first + $item->size;
    }
}
