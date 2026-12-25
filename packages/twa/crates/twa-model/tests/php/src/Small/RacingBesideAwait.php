<?php

declare(strict_types=1);

namespace Example\Small;

use Temporal\Activity\ActivityOptions;
use Temporal\Promise;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class RacingBesideAwait
{
    private bool $isDone = false;

    #[WorkflowMethod]
    public function run()
    {
        $work = Workflow::newActivityStub(Work::class, ActivityOptions::new()->withStartToCloseTimeout(5));
        $lasting = $work->a()->then(fn() => $this->isDone = true);
        Workflow::async(function () {
            yield Workflow::await(fn() => $this->isDone);
        });
        while (!$this->isDone) {
            yield Promise::race([$lasting, Workflow::timer(1)]);
        }
    }
}
