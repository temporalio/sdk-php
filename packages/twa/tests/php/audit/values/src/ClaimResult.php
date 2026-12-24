<?php

declare(strict_types=1);

namespace Example\Values;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ClaimResult
{
    #[WorkflowMethod]
    public function run()
    {
        $depot = Workflow::newActivityStub(Depot::class, ActivityOptions::new()->withStartToCloseTimeout(5));
        $claim = yield $depot->claim();
        if ($claim->isOpen && $claim->owner !== null) {
            foreach ($claim->channels as $channel) {
                yield $depot->ship();
            }
        }
    }
}
