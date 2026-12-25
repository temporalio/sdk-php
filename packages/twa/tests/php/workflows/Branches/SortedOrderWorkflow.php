<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SortedOrderWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $order = yield $shop->rows();
        if ($order[0] > 1) {
            yield $shop->refund();
        }
        sort($order);
        if ($order[0] > 1) {
            yield $shop->refund();
        }
    }
}
