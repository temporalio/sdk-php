<?php

declare(strict_types=1);

namespace App\Attack;

use App\Branches\Shop;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class HigherPropertyLimitWorkflow
{
    private float $limit = 0.5;

    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $this->limit = 200.5;
        $price = yield $shop->price();
        if ($price > $this->limit) {
            yield $shop->refund();
        } else {
            yield $shop->ship();
        }
    }
}
