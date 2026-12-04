<?php

declare(strict_types=1);

namespace Temporal\Tests\Benchmark\Scenario\Workflow;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ContinueAsNewWorkflow
{
    #[WorkflowMethod]
    public function handle(string $payload): \Generator
    {
        return yield Workflow::continueAsNew('EmptyWorkflow', [$payload]);
    }
}
