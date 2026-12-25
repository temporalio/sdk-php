<?php

declare(strict_types=1);

namespace App\Combined;

use App\Branches\Shop;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class HigherReducedPriceWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $price = yield $shop->price();
        $offset = 200;
        $count = array_reduce([$price], static fn(int $count, float $item) => $item > $offset ? $count + 1 : $count, 0);
        if ($count === 1) {
            yield $shop->refund();
        } else {
            yield $shop->ship();
        }
    }
}
