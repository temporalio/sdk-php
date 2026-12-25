<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NewOrderWorkflow
{
    private $order;

    #[WorkflowMethod]
    public function run($order)
    {
        $this->order = $order;
        $shop = Shop::activities();
        if ($this->order->total > 100) {
            yield $shop->refund();
        }
        $this->order = yield $shop->order();
        if ($this->order->total > 100) {
            yield $shop->refund();
        }
    }
}
