<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SixConditionsWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $price = yield $shop->price();
        $total = 0;
        if ($price > 1) {
            $total += 1;
        }
        if ($price > 2) {
            $total += 1;
        }
        if ($price > 3) {
            $total += 1;
        }
        if ($price > 4) {
            $total += 1;
        }
        if ($price > 5) {
            $total += 1;
        }
        if ($price > 6) {
            $total += 1;
        }
        yield $shop->ship();
    }
}
