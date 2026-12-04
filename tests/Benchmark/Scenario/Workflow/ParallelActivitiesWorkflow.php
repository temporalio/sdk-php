<?php

declare(strict_types=1);

namespace Temporal\Tests\Benchmark\Scenario\Workflow;

use Temporal\Activity\ActivityOptions;
use Temporal\Promise;
use Temporal\Tests\Benchmark\Scenario\Activity\BenchActivity;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ParallelActivitiesWorkflow
{
    #[WorkflowMethod]
    public function handle(int $count, string $payload): \Generator
    {
        $activity = Workflow::newActivityStub(
            BenchActivity::class,
            ActivityOptions::new()->withStartToCloseTimeout(10),
        );
        $promises = [];
        for ($i = 0; $i < $count; $i++) {
            $promises[] = $activity->echo($payload);
        }

        return yield Promise::all($promises);
    }
}
