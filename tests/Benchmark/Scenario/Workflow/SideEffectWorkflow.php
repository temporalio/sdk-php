<?php

declare(strict_types=1);

namespace Temporal\Tests\Benchmark\Scenario\Workflow;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SideEffectWorkflow
{
    #[WorkflowMethod]
    public function handle(int $count, string $payload): \Generator
    {
        for ($i = 0; $i < $count; $i++) {
            $payload = yield Workflow::sideEffect(static fn(): string => $payload);
        }

        return $payload;
    }
}
