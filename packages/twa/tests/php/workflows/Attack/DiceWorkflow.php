<?php

declare(strict_types=1);

namespace App\Attack;

use App\Branches\Shop;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class DiceWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $dice = clone new Dice();
        if ($dice->roll() > 3) {
            return;
        }
        if ($dice->roll() > 3) {
            yield $shop->ship();
        }
    }
}
