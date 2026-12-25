<?php

declare(strict_types=1);

namespace App\Semantics;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ChainedOwnStubWorkflow
{
    #[WorkflowMethod('ChainedOwnStub')]
    public function run()
    {
        return yield $this->make()->execute('pay', [], 'string');
    }

    private function make()
    {
        Workflow::timer(1);

        return Workflow::newUntypedActivityStub(ActivityOptions::new()->withStartToCloseTimeout(5));
    }
}
