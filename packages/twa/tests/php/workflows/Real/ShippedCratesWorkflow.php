<?php

declare(strict_types=1);

namespace App\Real;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ShippedCratesWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $activities = Shop::activities();
        $shipment = yield $activities->shipment();
        foreach ($shipment->crates as $crate) {
            if ($crate->isHeavy) {
                yield $activities->deploy();
            }
        }
    }
}
