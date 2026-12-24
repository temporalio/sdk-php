<?php

declare(strict_types=1);

namespace App\Combined;

use App\Branches\Shop;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class HigherSortedPriceWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $price = yield $shop->price();
        $prices = [120, (int) $price - 200 + 100];
        usort($prices, static fn(int $first, int $second) => $first <=> $second);
        if ($prices[0] === 120) {
            yield $shop->refund();
        } else {
            yield $shop->ship();
        }
    }
}
