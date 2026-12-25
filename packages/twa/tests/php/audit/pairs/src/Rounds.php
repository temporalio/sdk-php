<?php

declare(strict_types=1);

namespace Example\Pairs;

use Temporal\Activity\ActivityOptions;
use Temporal\Promise;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Rounds
{
    #[WorkflowMethod]
    public function run(int $count)
    {
        $activities = Workflow::newUntypedActivityStub(ActivityOptions::new()->withScheduleToCloseTimeout(60));
        $rounds = [];
        for ($round = 0; $round < $count; ++$round) {
            $rounds[] = $activities->execute('play', [$round]);
        }
        yield Promise::all($rounds);
    }
}
