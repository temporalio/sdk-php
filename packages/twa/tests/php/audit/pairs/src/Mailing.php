<?php

declare(strict_types=1);

namespace Example\Pairs;

use Temporal\Activity\ActivityOptions;
use Temporal\Promise;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Mailing
{
    #[WorkflowMethod]
    public function run(array $readers)
    {
        $activities = Workflow::newUntypedActivityStub(ActivityOptions::new()->withScheduleToCloseTimeout(60));
        $letters = [];
        foreach ($readers as $reader) {
            $letters[] = $activities->execute('send', [$reader]);
        }
        yield Promise::all($letters);
    }
}
