<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class DrainedQueueWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $queue = yield $shop->rows();
        while (true) {
            $order = array_shift($queue);
            if ($order === null) {
                break;
            }
            yield $shop->ship($order);
        }
    }
}
