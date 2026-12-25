<?php

declare(strict_types=1);

namespace Example\Types;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\CancellationScopeInterface;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Answered
{
    private ?CancellationScopeInterface $question = null;

    #[WorkflowMethod]
    public function run()
    {
        $checker = Workflow::newActivityStub(Checker::class, ActivityOptions::new()->withStartToCloseTimeout(10));
        $this->question = Workflow::async(static fn() => yield $checker->status());
        if (Answer::from(yield $this->question) === Answer::Yes) {
            yield $checker->paid();
        } else {
            yield $checker->alarm();
        }

        return 1;
    }
}
