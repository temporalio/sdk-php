<?php

declare(strict_types=1);

namespace Temporal\Tests\Acceptance\Extra\Workflow\FailureInfo;

use PHPUnit\Framework\Attributes\Test;
use Temporal\Api\Enums\V1\TimeoutType;
use Temporal\Client\WorkflowStubInterface;
use Temporal\DataConverter\EncodedValues;
use Temporal\Exception\Client\WorkflowFailedException;
use Temporal\Exception\Failure\ServerFailure;
use Temporal\Exception\Failure\TimeoutFailure;
use Temporal\Tests\Acceptance\App\Attribute\Stub;
use Temporal\Tests\Acceptance\App\TestCase;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

class FailureInfoTest extends TestCase
{
    #[Test]
    public function timeoutType(
        #[Stub('Extra_Workflow_FailureInfo_Timeout')] WorkflowStubInterface $stub,
    ): void {
        try {
            $stub->getResult();
            self::fail('The workflow must fail.');
        } catch (WorkflowFailedException $e) {
            $failure = $e->getPrevious();
            self::assertInstanceOf(TimeoutFailure::class, $failure);
            self::assertSame(TimeoutType::TIMEOUT_TYPE_HEARTBEAT, $failure->getTimeoutType());
        }
    }

    #[Test]
    public function serverNonRetryable(
        #[Stub('Extra_Workflow_FailureInfo_Server')] WorkflowStubInterface $stub,
    ): void {
        try {
            $stub->getResult();
            self::fail('The workflow must fail.');
        } catch (WorkflowFailedException $e) {
            $failure = $e->getPrevious();
            self::assertInstanceOf(ServerFailure::class, $failure);
            self::assertTrue($failure->isNonRetryable());
        }
    }
}

#[WorkflowInterface]
class TimeoutWorkflow
{
    #[WorkflowMethod('Extra_Workflow_FailureInfo_Timeout')]
    public function handle(): void
    {
        throw new TimeoutFailure('Timeout', EncodedValues::empty(), TimeoutType::TIMEOUT_TYPE_HEARTBEAT);
    }
}

#[WorkflowInterface]
class ServerWorkflow
{
    #[WorkflowMethod('Extra_Workflow_FailureInfo_Server')]
    public function handle(): void
    {
        throw new ServerFailure('Server failure', true);
    }
}
