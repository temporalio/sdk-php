<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Activity\ActivityInterface;
use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[ActivityInterface]
interface PriceActivity
{
    public function price(): float;
}

#[WorkflowInterface]
final class UnvaluedResultWorkflow
{
    #[WorkflowMethod('UnvaluedResult')]
    public function run()
    {
        $price = yield Workflow::newActivityStub(PriceActivity::class, ActivityOptions::new()->withStartToCloseTimeout(5))->price();
        yield Workflow::newUntypedActivityStub(ActivityOptions::new()->withStartToCloseTimeout(5))->execute('send', [$price]);

        return 'done';
    }
}
