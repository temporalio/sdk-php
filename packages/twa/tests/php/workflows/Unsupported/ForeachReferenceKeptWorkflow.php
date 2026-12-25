<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ForeachReferenceKeptWorkflow
{
    #[WorkflowMethod('ForeachReferenceKept')]
    public function run()
    {
        $items = [1, 2];
        foreach ($items as &$item) {
            $item *= 2;
        }
        yield Workflow::timer(1);
        $item = 5;

        return $items;
    }
}
