<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Activity\ActivityInterface;
use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[ActivityInterface]
interface LookupActivity
{
    public function lookup(): mixed;
}

#[WorkflowInterface]
final class ReturnedMixedResultWorkflow
{
    #[WorkflowMethod('ReturnedMixedResult')]
    public function run()
    {
        $found = yield Workflow::newActivityStub(LookupActivity::class, ActivityOptions::new()->withStartToCloseTimeout(5))->lookup();

        return $found;
    }
}
