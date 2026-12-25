<?php

declare(strict_types=1);

namespace App\Attack;

use App\Branches\Shop;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class BadIntervalWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        new \DateInterval(yield $shop->order());
    }
}
