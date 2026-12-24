<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReturnedQueueWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $queue = yield $shop->rows();
        while (count($queue) > 0) {
            $order = array_shift($queue);
            yield $shop->ship($order);
            if ($order > 5) {
                array_unshift($queue, $order);
                yield $shop->label();
            }
        }
    }
}
