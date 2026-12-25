<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SortedPricesWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $prices = [yield $shop->price(), yield $shop->price()];
        usort($prices, fn(float $first, float $second): int => $first > $second ? 1 : -1);
        if ($prices[0] > 99.5) {
            yield $shop->refund();
        } else {
            yield $shop->ship();
        }
    }
}
