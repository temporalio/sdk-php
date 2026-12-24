<?php

declare(strict_types=1);

namespace App\Combined;

use App\Branches\Shop;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class HigherFilteredPriceWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $price = yield $shop->price();
        $above = max(0, (int) $price - 200);
        if (array_filter([$above]) !== []) {
            yield $shop->refund();
        } else {
            yield $shop->ship();
        }
    }
}
