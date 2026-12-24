<?php

declare(strict_types=1);

namespace App\Attack;

use App\Branches\Shop;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ThirdRoundWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $count = 0;
        do {
            $count = $count + 1;
            if ($count === 4) {
                yield $shop->ship();
            }
            $price = yield $shop->price();
        } while ($price > 1.5);
    }
}
