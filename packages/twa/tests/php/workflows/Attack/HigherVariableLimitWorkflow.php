<?php

declare(strict_types=1);

namespace App\Attack;

use App\Branches\Shop;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class HigherVariableLimitWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $price = yield $shop->price();
        $limit = 200.5;
        if ($price > $limit) {
            yield $shop->refund();
        } else {
            yield $shop->ship();
        }
    }
}
