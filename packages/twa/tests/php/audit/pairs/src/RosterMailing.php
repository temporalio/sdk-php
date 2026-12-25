<?php

declare(strict_types=1);

namespace Example\Pairs;

use Temporal\Activity\ActivityOptions;
use Temporal\Promise;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class RosterMailing
{
    #[WorkflowMethod]
    public function run()
    {
        $office = Workflow::newActivityStub(Office::class, ActivityOptions::new()->withScheduleToCloseTimeout(60));
        $readers = (yield $office->roster())->readers;
        $letters = [];
        foreach ($readers as $reader) {
            $letters[] = $office->send($reader);
        }
        yield Promise::all($letters);
    }
}
