<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class AwaitedPricesWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $prices = [yield $shop->price(), yield $shop->price()];
        yield Workflow::await(fn() => array_filter($prices, fn(float $price) => $price > 99.5) !== []);
    }
}
