<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ForeachReferenceSharedWorkflow
{
    #[WorkflowMethod('ForeachReferenceShared')]
    public function run()
    {
        $items = [1, 2];
        $add = static function () use (&$items): void {
            $items[] = 3;
        };
        foreach ($items as &$item) {
            $item *= 2;
            $add();
        }
        unset($item);
        yield Workflow::timer(1);

        return $items;
    }
}
