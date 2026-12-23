<?php

declare(strict_types=1);

namespace App\Docblock;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LinesWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $activity = Workflow::newActivityStub(LinesActivity::class, ActivityOptions::new()->withStartToCloseTimeout(10));
        yield $activity->listed(new Listed([new Line(1)]));
        yield $activity->keyed(new Keyed(['first' => new Line(2)]));
        yield $activity->optional(new Optional([new Line(3)]));
        yield $activity->optional(new Optional(null));
    }
}
