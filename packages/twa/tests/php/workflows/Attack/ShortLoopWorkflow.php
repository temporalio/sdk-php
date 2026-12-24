<?php

declare(strict_types=1);

namespace App\Attack;

use App\Branches\Shop;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ShortLoopWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $count = 0;
        if ($count === 1) {
            yield $shop->ship();
        }
        do {
            $price = yield $shop->price();
        } while ($price > 1.5 && false);
    }
}
