<?php

declare(strict_types=1);

namespace App\Combined;

use App\Branches\Shop;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

const LIMIT = 99;

#[WorkflowInterface]
final class GlobalLimitWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $price = yield $shop->price();
        if ($price > LIMIT) {
            yield $shop->refund();
        } else {
            yield $shop->ship();
        }
    }
}
