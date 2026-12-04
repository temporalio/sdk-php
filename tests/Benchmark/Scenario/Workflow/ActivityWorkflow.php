<?php

declare(strict_types=1);

namespace Temporal\Tests\Benchmark\Scenario\Workflow;

use Temporal\Activity\ActivityOptions;
use Temporal\Tests\Benchmark\Scenario\Activity\BenchActivity;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ActivityWorkflow
{
    #[WorkflowMethod]
    public function handle(int $count, string $payload): \Generator
    {
        $activity = Workflow::newActivityStub(
            BenchActivity::class,
            ActivityOptions::new()->withStartToCloseTimeout(10),
        );
        for ($i = 0; $i < $count; $i++) {
            $payload = yield $activity->echo($payload);
        }

        return $payload;
    }
}
