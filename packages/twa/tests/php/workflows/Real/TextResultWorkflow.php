<?php

declare(strict_types=1);

namespace App\Real;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class TextResultWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $activities = Shop::activities();
        $order = yield $activities->order();
        if (is_string($order)) {
            yield $activities->report($order);
        }
    }
}
