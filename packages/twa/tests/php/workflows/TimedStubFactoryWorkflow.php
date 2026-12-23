<?php

declare(strict_types=1);

namespace App;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class TimedStubFactoryWorkflow
{
    #[WorkflowMethod('TimedStubFactory')]
    public function greet(string $name): \Generator
    {
        $activities = ActivityStubs::timedActivities();

        return yield $activities->composeGreeting('Hello', $name);
    }
}
