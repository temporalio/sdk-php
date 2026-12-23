<?php

declare(strict_types=1);

namespace Temporal\Tests\Acceptance\Extra\Activity\InheritedRetryOptions;

use PHPUnit\Framework\Attributes\Test;
use Temporal\Activity;
use Temporal\Activity\ActivityInterface;
use Temporal\Activity\ActivityMethod;
use Temporal\Activity\ActivityOptions;
use Temporal\Client\WorkflowStubInterface;
use Temporal\Common\MethodRetry;
use Temporal\Common\RetryOptions;
use Temporal\Tests\Acceptance\App\Attribute\RetryOptions as StubRetryOptions;
use Temporal\Tests\Acceptance\App\Attribute\Stub;
use Temporal\Tests\Acceptance\App\TestCase;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

class InheritedRetryOptionsTest extends TestCase
{
    #[Test]
    public static function activityGetsWorkflowRetryOptionsMergedWithMethodRetry(
        #[Stub(
            'Extra_Activity_InheritedRetryOptions',
            executionTimeout: '10 seconds',
            retryOptions: new StubRetryOptions(maximumInterval: '2 minutes', maximumAttempts: 1),
        )]
        WorkflowStubInterface $stub,
    ): void {
        self::assertSame([
            'initial_interval' => ['seconds' => 1, 'nanos' => 0],
            'backoff_coefficient' => 3.0,
            'maximum_interval' => ['seconds' => 120, 'nanos' => 0],
            'maximum_attempts' => 1,
            'non_retryable_error_types' => [],
        ], $stub->getResult(type: 'array'));
    }
}

#[WorkflowInterface]
class TestWorkflow
{
    #[WorkflowMethod(name: 'Extra_Activity_InheritedRetryOptions')]
    public function handle(): RetryOptions
    {
        return Workflow::newActivityStub(
            TestActivity::class,
            ActivityOptions::new()
                ->withStartToCloseTimeout(5)
                ->withRetryOptions(Workflow::getInfo()->retryOptions),
        )->retryOptions();
    }
}

#[ActivityInterface(prefix: 'Extra_Activity_InheritedRetryOptions.')]
class TestActivity
{
    #[ActivityMethod]
    #[MethodRetry(maximumAttempts: 5, backoffCoefficient: 3.0)]
    public function retryOptions(): RetryOptions
    {
        return Activity::getInfo()->retryOptions;
    }
}
