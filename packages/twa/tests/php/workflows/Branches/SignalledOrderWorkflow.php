<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SignalledOrderWorkflow
{
    private $order;

    #[SignalMethod]
    public function replace($order): void
    {
        $this->order = $order;
    }

    #[WorkflowMethod]
    public function run($order)
    {
        $this->order = $order;
        $shop = Shop::activities();
        if ($this->order->total > 100) {
            yield $shop->refund();
        }
        yield $shop->label();
        if ($this->order->total > 100) {
            yield $shop->refund();
        }
    }
}
