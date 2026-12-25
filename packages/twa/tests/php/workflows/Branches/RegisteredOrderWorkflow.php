<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class RegisteredOrderWorkflow
{
    private Order $order;

    #[WorkflowMethod]
    public function run()
    {
        $this->order = new Order(1.5);
        $order = registered($this->order);
        $order->total = 0.5;
        if ($this->order->total > 1.0) {
            yield Shop::activities()->ship();
        }
    }
}
