<?php

declare(strict_types=1);

namespace Temporal\Tests\Acceptance\Extra\Client\ResultRetryRun;

use PHPUnit\Framework\Attributes\Test;
use Temporal\Client\GRPC\ContextInterface;
use Temporal\Client\WorkflowClientInterface;
use Temporal\Client\WorkflowStubInterface;
use Temporal\Exception\Client\WorkflowFailedException;
use Temporal\Exception\Failure\ApplicationFailure;
use Temporal\Exception\Failure\TimeoutFailure;
use Temporal\Interceptor\GrpcClientInterceptor;
use Temporal\Interceptor\PipelineProvider;
use Temporal\Interceptor\SimplePipelineProvider;
use Temporal\Tests\Acceptance\App\Attribute\Client;
use Temporal\Tests\Acceptance\App\Attribute\RetryOptions;
use Temporal\Tests\Acceptance\App\Attribute\Stub;
use Temporal\Tests\Acceptance\App\TestCase;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

class ResultRetryRunTest extends TestCase
{
    public function realCloseEvents(): PipelineProvider
    {
        return new SimplePipelineProvider([new FollowsNextRunIdInterceptor()]);
    }

    #[Test]
    public function failedAttemptsGiveTheResultOfTheRetryRun(
        #[Stub(
            'Extra_Client_ResultRetryRun_FailUntil',
            args: [3],
            retryOptions: new RetryOptions(maximumAttempts: 3),
        )]
        #[Client(pipelineProvider: [self::class, 'realCloseEvents'])]
        WorkflowStubInterface $stub,
        WorkflowClientInterface $client,
    ): void {
        $firstRunId = $stub->getExecution()->getRunID();

        $this->assertSame('attempt 3 completed', $stub->getResult(timeout: 30));
        $this->assertNotSame($firstRunId, $stub->getExecution()->getRunID());
        $this->assertSame($this->latestRunId($client, $stub), $stub->getExecution()->getRunID());
    }

    #[Test]
    public function timedOutAttemptGivesTheResultOfTheRetryRun(
        #[Stub(
            'Extra_Client_ResultRetryRun_TimeOutOnce',
            retryOptions: new RetryOptions(maximumAttempts: 2),
            runTimeout: '2 seconds',
        )]
        #[Client(pipelineProvider: [self::class, 'realCloseEvents'])]
        WorkflowStubInterface $stub,
        WorkflowClientInterface $client,
    ): void {
        $firstRunId = $stub->getExecution()->getRunID();

        $this->assertSame('attempt 2 completed', $stub->getResult(timeout: 30));
        $this->assertNotSame($firstRunId, $stub->getExecution()->getRunID());
        $this->assertSame($this->latestRunId($client, $stub), $stub->getExecution()->getRunID());
    }

    #[Test]
    public function retryRunThatContinuesAsNewGivesTheResultOfTheLastRun(
        #[Stub(
            'Extra_Client_ResultRetryRun_FailThenContinueAsNew',
            retryOptions: new RetryOptions(maximumAttempts: 2),
        )]
        #[Client(pipelineProvider: [self::class, 'realCloseEvents'])]
        WorkflowStubInterface $stub,
        WorkflowClientInterface $client,
    ): void {
        $this->assertSame('continued run completed', $stub->getResult(timeout: 30));
        $this->assertSame($this->latestRunId($client, $stub), $stub->getExecution()->getRunID());
    }

    #[Test]
    public function exhaustedRetriesThrowTheFailureOfTheLastAttempt(
        #[Stub(
            'Extra_Client_ResultRetryRun_FailUntil',
            args: [10],
            retryOptions: new RetryOptions(maximumAttempts: 2),
        )]
        #[Client(pipelineProvider: [self::class, 'realCloseEvents'])]
        WorkflowStubInterface $stub,
        WorkflowClientInterface $client,
    ): void {
        try {
            $stub->getResult(timeout: 30);
            $this->fail('The workflow must fail after the last attempt.');
        } catch (WorkflowFailedException $e) {
            $failure = $e->getPrevious();
            $this->assertInstanceOf(ApplicationFailure::class, $failure);
            $this->assertSame('AttemptFailed: attempt 2 failed', $failure->getOriginalMessage());
            $this->assertSame($this->latestRunId($client, $stub), $e->getExecution()->getRunID());
        }
    }

    #[Test]
    public function cronWorkflowGivesTheCloseOfTheLastRun(
        #[Stub(
            'Extra_Client_ResultRetryRun_Cron',
            executionTimeout: '5 seconds',
            cronSchedule: '@every 1s',
        )]
        #[Client(pipelineProvider: [self::class, 'realCloseEvents'])]
        WorkflowStubInterface $stub,
        WorkflowClientInterface $client,
    ): void {
        $firstRunId = $stub->getExecution()->getRunID();

        try {
            $stub->getResult(timeout: 30);
            $this->fail('The cron chain must time out.');
        } catch (WorkflowFailedException $e) {
            $this->assertInstanceOf(TimeoutFailure::class, $e->getPrevious());
            $this->assertNotSame($firstRunId, $e->getExecution()->getRunID());
            $this->assertSame($this->latestRunId($client, $stub), $e->getExecution()->getRunID());
        }
    }

    private function latestRunId(WorkflowClientInterface $client, WorkflowStubInterface $stub): string
    {
        return $client
            ->newUntypedRunningWorkflowStub($stub->getExecution()->getID())
            ->describe()
            ->info
            ->execution
            ->getRunID();
    }
}

final class FollowsNextRunIdInterceptor implements GrpcClientInterceptor
{
    public function interceptCall(string $method, object $arg, ContextInterface $ctx, callable $next): object
    {
        return $next(
            $method,
            $arg,
            $ctx->withMetadata($ctx->getMetadata() + ['supported-features' => ['follows-next-run-id']]),
        );
    }
}

#[WorkflowInterface]
class FailUntilWorkflow
{
    #[WorkflowMethod('Extra_Client_ResultRetryRun_FailUntil')]
    public function run(int $successfulAttempt): string
    {
        $attempt = Workflow::getInfo()->attempt;
        if ($attempt < $successfulAttempt) {
            throw new ApplicationFailure("attempt {$attempt} failed", 'AttemptFailed', false);
        }

        return "attempt {$attempt} completed";
    }
}

#[WorkflowInterface]
class TimeOutOnceWorkflow
{
    #[WorkflowMethod('Extra_Client_ResultRetryRun_TimeOutOnce')]
    public function run(): string
    {
        $attempt = Workflow::getInfo()->attempt;
        if ($attempt === 1) {
            Workflow::timer('1 minute');
        }

        return "attempt {$attempt} completed";
    }
}

#[WorkflowInterface]
class FailThenContinueAsNewWorkflow
{
    #[WorkflowMethod('Extra_Client_ResultRetryRun_FailThenContinueAsNew')]
    public function run(bool $continued = false): string
    {
        if ($continued) {
            return 'continued run completed';
        }

        $attempt = Workflow::getInfo()->attempt;
        if ($attempt === 1) {
            throw new ApplicationFailure("attempt {$attempt} failed", 'AttemptFailed', false);
        }

        return Workflow::continueAsNew('Extra_Client_ResultRetryRun_FailThenContinueAsNew', [true]);
    }
}

#[WorkflowInterface]
class CronWorkflow
{
    #[WorkflowMethod('Extra_Client_ResultRetryRun_Cron')]
    public function run(): string
    {
        return 'cron run completed';
    }
}
