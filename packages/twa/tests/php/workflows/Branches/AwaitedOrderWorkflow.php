<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class AwaitedOrderWorkflow
{
    private $order;

    #[WorkflowMethod]
    public function run($order)
    {
        $this->order = $order;
        $shop = Shop::activities();
        yield Workflow::await(fn() => $this->order->total > 100);
        if ($this->order->total > 100) {
            yield $shop->refund();
        } else {
            yield $shop->ship();
        }
    }
}
