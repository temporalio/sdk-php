<?php

declare(strict_types=1);

namespace App\Run;

use App\Activities;
use Temporal\Activity\ActivityOptions;
use Temporal\Common\RetryOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ObservedOptionWorkflow
{
    #[WorkflowMethod('ObservedOption')]
    public function run(): \Generator
    {
        $activities = Workflow::newActivityStub(
            Activities::class,
            ActivityOptions::new()
                ->withStartToCloseTimeout(5)
                ->withRetryOptions(self::retryOptions()),
        );
        yield $activities->withdraw('A', 'ref', 1);

        return 'done';
    }

    private static function retryOptions(): RetryOptions
    {
        return RetryOptions::new()->withMaximumAttempts((int) max(1.0, (float) config('attempts')));
    }
}
