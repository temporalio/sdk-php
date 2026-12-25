<?php

declare(strict_types=1);

namespace App\Combined;

use App\Branches\Shop;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class FilteredLimitWorkflow
{
    private const LIMIT = 99;

    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $price = yield $shop->price();
        if (array_filter([$price], static fn(float $item) => $item > self::LIMIT) !== []) {
            yield $shop->refund();
        } else {
            yield $shop->ship();
        }
    }
}
