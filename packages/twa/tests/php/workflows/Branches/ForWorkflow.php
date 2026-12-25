<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ForWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $price = yield $shop->price();
        for ($round = 0; $price > $round; $round++) {
            yield $shop->ship();
        }
    }
}
