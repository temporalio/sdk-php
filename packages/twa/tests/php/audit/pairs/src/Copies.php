<?php

declare(strict_types=1);

namespace Example\Pairs;

use Temporal\Activity\ActivityOptions;
use Temporal\Promise;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Copies
{
    #[WorkflowMethod]
    public function run(Letter $letter)
    {
        $activities = Workflow::newUntypedActivityStub(ActivityOptions::new()->withScheduleToCloseTimeout(60));
        $letters = [];
        foreach ($letter->readers as $reader) {
            $letters[] = $activities->execute('send', [$reader]);
        }
        yield Promise::all($letters);
    }
}
