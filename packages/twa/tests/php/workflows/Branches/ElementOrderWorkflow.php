<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ElementOrderWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $order = yield $shop->rows();
        if ($order['paid']) {
            yield $shop->refund();
        }
        $order['paid'] = true;
        if ($order['paid']) {
            yield $shop->refund();
        }
    }
}
