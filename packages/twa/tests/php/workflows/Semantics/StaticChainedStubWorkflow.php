<?php

declare(strict_types=1);

namespace App\Semantics;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class StaticChainedStubWorkflow
{
    #[WorkflowMethod('StaticChainedStub')]
    public function run()
    {
        return yield self::make()->execute('pay', [], 'string');
    }

    private static function make()
    {
        Workflow::timer(1);

        return Workflow::newUntypedActivityStub(ActivityOptions::new()->withStartToCloseTimeout(5));
    }
}
