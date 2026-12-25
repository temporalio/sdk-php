<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class DiscountedOrderWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $order = new Order(yield $shop->price());
        if ($order->total > 100) {
            yield $shop->refund();
        }
        $order->discount();
        if ($order->total > 100) {
            yield $shop->refund();
        }
    }
}
