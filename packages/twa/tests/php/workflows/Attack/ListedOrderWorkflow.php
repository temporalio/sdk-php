<?php

declare(strict_types=1);

namespace App\Attack;

use App\Branches\Order;
use App\Branches\Shop;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ListedOrderWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $order = new Order(yield $shop->price());
        $list = [1.5, $order];
        if ($list[1]->total > 1.5) {
            $order->discount();
            if ($list[1]->total > 1.5) {
                return;
            }
            yield $shop->ship();
        }
    }
}
