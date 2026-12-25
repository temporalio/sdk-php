<?php

declare(strict_types=1);

namespace App\Attack;

use App\Branches\Shop;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CarbonWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $day = \Carbon\Carbon::parse('2026-01-01');
        $limit = \Carbon\Carbon::parse('2026-01-02');
        if ($day > $limit) {
            return;
        }
        $day->addDays(3);
        if ($day > $limit) {
            yield $shop->ship();
        }
    }
}
