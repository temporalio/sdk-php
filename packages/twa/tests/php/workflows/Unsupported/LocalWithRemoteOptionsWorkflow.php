<?php

declare(strict_types=1);

namespace App\Unsupported;

use App\Run\LocalGreeting;
use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LocalWithRemoteOptionsWorkflow
{
    #[WorkflowMethod('LocalWithRemoteOptions')]
    public function greet(string $name): \Generator
    {
        $greeting = Workflow::newActivityStub(LocalGreeting::class, ActivityOptions::new()->withStartToCloseTimeout(5));
        return yield $greeting->greet($name);
    }
}
