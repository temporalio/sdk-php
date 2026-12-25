<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class HigherPaidWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $price = yield $shop->price();
        if ($price > 100.5) {
            yield $shop->ship();
        } else {
            yield $shop->ship();
        }
    }
}
