<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class KnownCountQueueWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $queue = [yield $shop->price(), yield $shop->price(), yield $shop->price()];
        while (count($queue) > 0) {
            $price = array_shift($queue);
            yield $shop->ship($price);
        }
    }
}
