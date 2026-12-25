<?php

declare(strict_types=1);

namespace Example\Small;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Offers
{
    #[WorkflowMethod]
    public function run()
    {
        $work = Workflow::newActivityStub(Work::class, ActivityOptions::new()->withStartToCloseTimeout(5));
        while (true) {
            try {
                yield $work->a();

                return;
            } catch (\Throwable) {
            }
        }
    }

    #[SignalMethod]
    public function ping(): void {}
}
