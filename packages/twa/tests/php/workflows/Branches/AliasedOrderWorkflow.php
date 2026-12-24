<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class AliasedOrderWorkflow
{
    #[WorkflowMethod]
    public function run($order)
    {
        $shop = Shop::activities();
        if ($order->paid) {
            yield $shop->refund();
        }
        $other = $order;
        $other->paid = true;
        if ($order->paid) {
            yield $shop->refund();
        }
    }
}
