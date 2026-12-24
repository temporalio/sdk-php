<?php

declare(strict_types=1);

namespace App\Combined;

use App\Branches\Shop;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class HigherMappedLimitWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $price = yield $shop->price();
        $prices = array_map(static fn(float $item) => $item - 200, [$price]);
        if ($prices[0] > 0) {
            yield $shop->refund();
        } else {
            yield $shop->ship();
        }
    }
}
