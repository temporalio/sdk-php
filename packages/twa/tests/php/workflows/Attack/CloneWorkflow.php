<?php

declare(strict_types=1);

namespace App\Attack;

use App\Branches\Order;
use App\Branches\Shop;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CloneWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $cart = new Cart(new Order(yield $shop->price()));
        $copy = clone $cart;
        if ($copy->order->total > 1.5) {
            $cart->order->discount();
            if ($copy->order->total > 1.5) {
                return;
            }
            yield $shop->ship();
        }
    }
}
