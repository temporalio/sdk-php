<?php

declare(strict_types=1);

namespace App\Attack;

use App\Branches\Shop;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SumWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $order = yield $shop->order();

        return $order + 1;
    }
}
