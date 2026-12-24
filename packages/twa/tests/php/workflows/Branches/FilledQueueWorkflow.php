<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class FilledQueueWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $queue = yield $shop->rows();
        do {
            $order = array_shift($queue);
            yield $shop->ship($order);
        } while ($queue !== []);
        array_unshift($queue, 1);
        $first = array_shift($queue);
        array_push($queue, 2);

        return $first;
    }
}
