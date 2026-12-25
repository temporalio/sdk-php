<?php

declare(strict_types=1);

namespace App;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ChainedStubFactoryWorkflow
{
    #[WorkflowMethod('ChainedStubFactory')]
    public function greet(string $name): \Generator
    {
        return yield ActivityStubs::untypedTimedActivities()->execute('composeGreeting', ['Hello', $name], 'string');
    }
}
