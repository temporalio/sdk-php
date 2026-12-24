<?php

declare(strict_types=1);

namespace App\Real;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CratesOrBoxesWorkflow
{
    #[WorkflowMethod]
    public function run(bool $big)
    {
        $activities = Shop::activities();
        $shipment = yield $activities->shipment();
        $items = $big ? $shipment->crates : $shipment->boxes;
        foreach ($items as $item) {
            if (is_bool($item->isHeavy)) {
                yield $activities->deploy();
            }
        }
    }
}
