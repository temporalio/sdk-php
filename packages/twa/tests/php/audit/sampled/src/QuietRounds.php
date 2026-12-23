<?php

declare(strict_types=1);

namespace Example\Sampled;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class QuietRounds
{
    private array $picked = [];

    #[WorkflowMethod]
    public function run()
    {
        $picker = Workflow::newActivityStub(Picker::class, ActivityOptions::new()->withStartToCloseTimeout(10));
        $round = 0;
        while (true) {
            yield Workflow::timer(60);
            $this->picked[] = yield $picker->pick();
            $round++;
            if ($round === 12) {
                return $round;
            }
        }
    }
}
