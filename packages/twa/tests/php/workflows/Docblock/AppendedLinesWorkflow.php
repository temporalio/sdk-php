<?php

declare(strict_types=1);

namespace App\Docblock;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class AppendedLinesWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $activity = Workflow::newActivityStub(BasketActivity::class, ActivityOptions::new()->withStartToCloseTimeout(10));
        $basket = yield $activity->load();
        $basket->lines[] = new Line(5);
        yield $activity->store($basket);
    }
}
