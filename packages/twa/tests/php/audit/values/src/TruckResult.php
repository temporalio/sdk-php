<?php

declare(strict_types=1);

namespace Example\Values;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class TruckResult
{
    #[WorkflowMethod]
    public function run()
    {
        $depot = Workflow::newActivityStub(Depot::class, ActivityOptions::new()->withStartToCloseTimeout(5));
        $truck = yield $depot->truck();
        foreach ($truck->parcels as $parcel) {
            yield $depot->ship();
        }
    }
}
