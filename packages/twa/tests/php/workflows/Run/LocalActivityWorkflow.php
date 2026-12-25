<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Activity\LocalActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LocalActivityWorkflow
{
    #[WorkflowMethod('LocalActivity')]
    public function greet(string $name): \Generator
    {
        $greeting = Workflow::newActivityStub(LocalGreeting::class, LocalActivityOptions::new()->withStartToCloseTimeout(5));

        return yield $greeting->greet($name);
    }
}
