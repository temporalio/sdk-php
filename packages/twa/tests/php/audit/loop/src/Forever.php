<?php

declare(strict_types=1);

namespace Example\Loop;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Forever
{
    private array $picked = [];

    #[WorkflowMethod]
    public function run()
    {
        $picker = Workflow::newActivityStub(Picker::class, ActivityOptions::new()->withStartToCloseTimeout(10));
        while (true) {
            $this->picked[] = yield $picker->pick();
        }
    }
}
