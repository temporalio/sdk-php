<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class MappedPricesWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $prices = [yield $shop->price(), yield $shop->price()];
        $names = array_map(fn(float $price): string => $price > 99.5 ? 'high' : 'low', $prices);
        if ($names[0] === 'high') {
            yield $shop->refund();
        } else {
            yield $shop->ship();
        }
    }
}
