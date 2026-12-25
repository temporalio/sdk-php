<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NestedLoopWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $price = yield $shop->price();
        for ($order = 0; $order < 2; $order++) {
            while ($price > 1.5) {
                yield $shop->ship();
                continue 2;
            }
            yield $shop->label();
        }
    }
}
