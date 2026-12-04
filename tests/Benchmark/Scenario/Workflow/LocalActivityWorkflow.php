<?php

declare(strict_types=1);

namespace Temporal\Tests\Benchmark\Scenario\Workflow;

use Temporal\Activity\LocalActivityOptions;
use Temporal\Tests\Benchmark\Scenario\Activity\BenchLocalActivity;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LocalActivityWorkflow
{
    #[WorkflowMethod]
    public function handle(int $count, string $payload): \Generator
    {
        $activity = Workflow::newActivityStub(
            BenchLocalActivity::class,
            LocalActivityOptions::new()->withStartToCloseTimeout(10),
        );
        for ($i = 0; $i < $count; $i++) {
            $payload = yield $activity->echo($payload);
        }

        return $payload;
    }
}
