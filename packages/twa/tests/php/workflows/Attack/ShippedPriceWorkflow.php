<?php

declare(strict_types=1);

namespace App\Attack;

use App\Branches\Shop;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ShippedPriceWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $price = yield $shop->price();
        if ($price > 99.5) {
            yield $shop->ship();
        }
    }
}
