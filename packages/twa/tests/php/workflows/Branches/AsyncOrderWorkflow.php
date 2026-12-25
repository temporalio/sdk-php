<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class AsyncOrderWorkflow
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
        yield Workflow::async(function () use ($shop) {
            $this->order = yield $shop->order();
        });
        if ($this->order->total > 100) {
            yield $shop->refund();
        }
    }
}
