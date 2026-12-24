<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NewPriceWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $price = yield $shop->price();
        if ($price > 1.5) {
            yield $shop->refund();
        }
        $price = yield $shop->price();
        if ($price > 1.5) {
            yield $shop->ship();
        }
    }
}
