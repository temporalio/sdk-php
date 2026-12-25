<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ThenPriceWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $discount = $shop->price()->then(fn($price) => $price);
        $price = yield $discount;
        if ($price > 99.5) {
            yield $shop->ship();
        }
    }
}
