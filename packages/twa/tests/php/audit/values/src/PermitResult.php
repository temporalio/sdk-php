<?php

declare(strict_types=1);

namespace Example\Values;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class PermitResult
{
    #[WorkflowMethod]
    public function run()
    {
        $depot = Workflow::newActivityStub(Depot::class, ActivityOptions::new()->withStartToCloseTimeout(5));
        $permit = yield $depot->permit();
        if ($permit->isPaid && $permit->isSigned && !$permit->isStamped && !$permit->isSent) {
            yield $depot->ship();
        }
    }
}
