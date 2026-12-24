<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReferencedOrderWorkflow
{
    private function pay(array &$order): void
    {
        $order['paid'] = true;
    }

    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $order = yield $shop->rows();
        if ($order['paid']) {
            yield $shop->refund();
        }
        $this->pay($order);
        if ($order['paid']) {
            yield $shop->refund();
        }
    }
}
