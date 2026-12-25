<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Activity\ActivityInterface;
use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[ActivityInterface]
interface RateActivity
{
    public function rate(): float;
}

#[WorkflowInterface]
final class UnvaluedConditionWorkflow
{
    #[WorkflowMethod('UnvaluedCondition')]
    public function run()
    {
        $rate = yield Workflow::newActivityStub(RateActivity::class, ActivityOptions::new()->withStartToCloseTimeout(5))->rate();

        return $rate > 5 ? 'high' : 'low';
    }
}
