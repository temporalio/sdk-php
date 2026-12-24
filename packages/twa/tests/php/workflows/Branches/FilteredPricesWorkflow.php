<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class FilteredPricesWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $prices = [yield $shop->price(), yield $shop->price()];
        $high = array_filter($prices, fn(float $price) => $price > 99.5);
        foreach ($high as $price) {
            yield $shop->refund();
        }
    }
}
