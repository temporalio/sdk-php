<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class KeyedOrderWorkflow
{
    #[WorkflowMethod]
    public function run($order)
    {
        $shop = Shop::activities();
        if ($order['paid']) {
            yield $shop->refund();
        }
        $order['paid'] = true;
        if ($order['paid']) {
            yield $shop->refund();
        }
    }
}
