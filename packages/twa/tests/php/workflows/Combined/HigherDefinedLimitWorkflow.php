<?php

declare(strict_types=1);

namespace App\Combined;

use App\Branches\Shop;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

define('SHOP_LIMIT', 200);

#[WorkflowInterface]
final class HigherDefinedLimitWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $price = yield $shop->price();
        if ($price > SHOP_LIMIT) {
            yield $shop->refund();
        } else {
            yield $shop->ship();
        }
    }
}
