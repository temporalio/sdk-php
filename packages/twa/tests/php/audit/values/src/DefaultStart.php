<?php

declare(strict_types=1);

namespace Example\Values;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class DefaultStart
{
    #[WorkflowMethod]
    public function run(?Parcel $parcel = null)
    {
        $depot = Workflow::newActivityStub(Depot::class, ActivityOptions::new()->withStartToCloseTimeout(5));
        if ($parcel !== null) {
            yield $depot->ship();
        }
    }
}
