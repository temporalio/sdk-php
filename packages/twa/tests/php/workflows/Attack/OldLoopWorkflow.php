<?php

declare(strict_types=1);

namespace App\Attack;

use App\Branches\Shop;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class OldLoopWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $price = yield $shop->price();
        $count = 0;
        while ($price > 1.5) {
            $count = $count + 1;
            yield $shop->ship();
            $price = yield $shop->price();
        }
    }
}
