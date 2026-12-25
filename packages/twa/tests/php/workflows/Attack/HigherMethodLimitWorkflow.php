<?php

declare(strict_types=1);

namespace App\Attack;

use App\Branches\Shop;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class HigherMethodLimitWorkflow
{
    private function isHigh(float $price): bool
    {
        return $price > 200.5;
    }

    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $price = yield $shop->price();
        if ($this->isHigh($price)) {
            yield $shop->refund();
        } else {
            yield $shop->ship();
        }
    }
}
