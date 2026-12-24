<?php

declare(strict_types=1);

namespace App\Attack;

use App\Branches\Shop;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SwappedBranchLimitWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $rows = yield $shop->rows();
        $price = yield $shop->price();
        if ($rows === []) {
            $limit = 200.5;
        } else {
            $limit = 99.5;
        }
        if ($price > $limit) {
            yield $shop->refund();
        } else {
            yield $shop->ship();
        }
    }
}
