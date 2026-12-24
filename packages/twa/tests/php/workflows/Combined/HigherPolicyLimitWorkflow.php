<?php

declare(strict_types=1);

namespace App\Combined;

use App\Branches\Shop;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class HigherPolicyLimitWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $price = yield $shop->price();
        if ((new Policy())->isRefunded($price, 200)) {
            yield $shop->refund();
        } else {
            yield $shop->ship();
        }
    }
}
