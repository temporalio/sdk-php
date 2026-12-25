<?php

declare(strict_types=1);

namespace App\Attack;

use App\Branches\Shop;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NewLoopWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $price = yield $shop->price();
        $count = 0;
        while ($price > 1.5) {
            $count = $count + 1;
            if ($count === 3) {
                yield $shop->refund();
            } else {
                yield $shop->ship();
            }
            $price = yield $shop->price();
        }
    }
}
