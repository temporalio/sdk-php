<?php

declare(strict_types=1);

namespace Temporal\Tests\Benchmark\Scenario\Workflow;

use Temporal\Activity\ActivityOptions;
use Temporal\Common\RetryOptions;
use Temporal\Exception\Failure\ActivityFailure;
use Temporal\Tests\Benchmark\Scenario\Activity\BenchActivity;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ActivityFailureWorkflow
{
    #[WorkflowMethod]
    public function handle(): \Generator
    {
        $activity = Workflow::newActivityStub(
            BenchActivity::class,
            ActivityOptions::new()
                ->withStartToCloseTimeout(10)
                ->withRetryOptions(RetryOptions::new()->withMaximumAttempts(1)),
        );
        try {
            yield $activity->fail();
        } catch (ActivityFailure $failure) {
            return $failure->getPrevious()?->getMessage();
        }

        return null;
    }
}
