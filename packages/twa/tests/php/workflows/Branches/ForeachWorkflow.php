<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ForeachWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $price = yield $shop->price();
        foreach ($price->orders as $position => $order) {
            yield $shop->ship();
            if ($position === 0) {
                yield $shop->label();
            }
        }
    }
}
