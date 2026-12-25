<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LaterPriceWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $price = yield $shop->price();
        for ($round = 0; $round < 2; $round++) {
            if ($price > 1.5) {
                yield $shop->refund();
            }
            $price = yield $shop->price();
        }
    }
}
