<?php

declare(strict_types=1);

namespace Example\Values;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class TownsResult
{
    #[WorkflowMethod]
    public function run()
    {
        $depot = Workflow::newActivityStub(Depot::class, ActivityOptions::new()->withStartToCloseTimeout(5));
        $towns = yield $depot->towns();
        foreach (array_filter($towns, is_string(...)) as $town) {
            yield $depot->ship();
        }
    }
}
