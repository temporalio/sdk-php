<?php

declare(strict_types=1);

namespace Example\Values;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ClaimStart
{
    #[WorkflowMethod]
    public function run(?Claim $claim)
    {
        $depot = Workflow::newActivityStub(Depot::class, ActivityOptions::new()->withStartToCloseTimeout(5));
        if ($claim !== null && !$claim->isOpen) {
            yield $depot->ship();
        }
    }
}
