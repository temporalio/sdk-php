<?php

declare(strict_types=1);

namespace Example\Types;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Tried
{
    #[WorkflowMethod]
    public function run()
    {
        $checker = Workflow::newActivityStub(Checker::class, ActivityOptions::new()->withStartToCloseTimeout(10));
        $answer = Answer::tryFrom(yield $checker->status());
        if ($answer === null) {
            yield $checker->alarm();
        } elseif ($answer === Answer::Yes) {
            yield $checker->paid();
        }

        return 1;
    }
}
