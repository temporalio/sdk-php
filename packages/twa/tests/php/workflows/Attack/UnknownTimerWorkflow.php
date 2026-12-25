<?php

declare(strict_types=1);

namespace App\Attack;

use App\Branches\Shop;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnknownTimerWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        yield Workflow::timer(yield $shop->order());
    }
}
