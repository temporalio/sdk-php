<?php

declare(strict_types=1);

namespace Example\Values;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ParcelUpdate
{
    private ?Parcel $parcel = null;

    #[Workflow\UpdateMethod]
    public function arrive(?Parcel $parcel): void
    {
        $this->parcel = $parcel;
    }

    #[WorkflowMethod]
    public function run()
    {
        $depot = Workflow::newActivityStub(Depot::class, ActivityOptions::new()->withStartToCloseTimeout(5));
        yield Workflow::timer(5);
        if ($this->parcel !== null) {
            yield $depot->ship();
        }
    }
}
