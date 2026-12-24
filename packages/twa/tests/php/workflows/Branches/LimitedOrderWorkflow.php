<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LimitedOrderWorkflow
{
    private $order;

    #[WorkflowMethod]
    public function run($order, $limit)
    {
        $this->order = $order;
        $shop = Shop::activities();
        if ($this->order->total > $limit) {
            yield $shop->refund();
        }
        $this->order = yield $shop->order();
        if ($this->order->total > $limit) {
            yield $shop->refund();
        }
    }
}
