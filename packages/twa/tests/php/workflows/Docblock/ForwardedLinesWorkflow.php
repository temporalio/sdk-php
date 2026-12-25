<?php

declare(strict_types=1);

namespace App\Docblock;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ForwardedLinesWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $activity = Workflow::newActivityStub(LinesActivity::class, ActivityOptions::new()->withStartToCloseTimeout(10));
        $loaded = yield $activity->load();
        yield $activity->listed($loaded);
    }
}
