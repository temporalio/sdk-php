<?php

declare(strict_types=1);

namespace App\Real;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class TestedResultWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $activities = Shop::activities();
        $order = yield $activities->order();
        if ($order instanceof Order && $order->isPaid()) {
            yield $activities->report('paid');
        }
    }
}
