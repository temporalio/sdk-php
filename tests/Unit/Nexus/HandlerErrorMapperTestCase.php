<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Nexus;

use Google\Rpc\Code;
use Temporal\DataConverter\EncodedValues;
use Temporal\Exception\Client\ServiceClientException;
use Temporal\Exception\Client\WorkflowException;
use Temporal\Exception\Client\WorkflowExecutionAlreadyStartedException;
use Temporal\Exception\Client\WorkflowFailedException;
use Temporal\Exception\Client\WorkflowNotFoundException;
use Temporal\Exception\Client\WorkflowServiceException;
use Temporal\Exception\Failure\ApplicationFailure;
use Temporal\Internal\Nexus\HandlerErrorMapper;
use Temporal\Workflow\WorkflowExecution;
use Temporal\Nexus\Exception\ErrorType;
use Temporal\Nexus\Exception\HandlerException;
use Temporal\Nexus\Exception\RetryBehavior;
use PHPUnit\Framework\Attributes\CoversClass;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\Attributes\UsesClass;
use Temporal\Tests\Unit\AbstractUnit;

#[CoversClass(HandlerErrorMapper::class)]
#[UsesClass(HandlerException::class)]
#[UsesClass(ErrorType::class)]
#[UsesClass(RetryBehavior::class)]
final class HandlerErrorMapperTestCase extends AbstractUnit
{
    /**
     * @return iterable<string, array{0: int, 1: ErrorType, 2: RetryBehavior}>
     */
    public static function grpcCodeMatrix(): iterable
    {
        yield 'INVALID_ARGUMENT → BadRequest' => [Code::INVALID_ARGUMENT, ErrorType::BadRequest, RetryBehavior::Unspecified];
        yield 'ALREADY_EXISTS → Internal/NonRetryable' => [Code::ALREADY_EXISTS, ErrorType::Internal, RetryBehavior::NonRetryable];
        yield 'FAILED_PRECONDITION → Internal/NonRetryable' => [Code::FAILED_PRECONDITION, ErrorType::Internal, RetryBehavior::NonRetryable];
        yield 'OUT_OF_RANGE → Internal/NonRetryable' => [Code::OUT_OF_RANGE, ErrorType::Internal, RetryBehavior::NonRetryable];
        yield 'ABORTED → Unavailable' => [Code::ABORTED, ErrorType::Unavailable, RetryBehavior::Unspecified];
        yield 'UNAVAILABLE → Unavailable' => [Code::UNAVAILABLE, ErrorType::Unavailable, RetryBehavior::Unspecified];
        yield 'CANCELLED → Internal' => [Code::CANCELLED, ErrorType::Internal, RetryBehavior::Unspecified];
        yield 'DATA_LOSS → Internal' => [Code::DATA_LOSS, ErrorType::Internal, RetryBehavior::Unspecified];
        yield 'INTERNAL → Internal' => [Code::INTERNAL, ErrorType::Internal, RetryBehavior::Unspecified];
        yield 'UNKNOWN → Internal' => [Code::UNKNOWN, ErrorType::Internal, RetryBehavior::Unspecified];
        yield 'UNAUTHENTICATED → Internal' => [Code::UNAUTHENTICATED, ErrorType::Internal, RetryBehavior::Unspecified];
        yield 'PERMISSION_DENIED → Internal' => [Code::PERMISSION_DENIED, ErrorType::Internal, RetryBehavior::Unspecified];
        yield 'NOT_FOUND → NotFound' => [Code::NOT_FOUND, ErrorType::NotFound, RetryBehavior::Unspecified];
        yield 'RESOURCE_EXHAUSTED → ResourceExhausted' => [Code::RESOURCE_EXHAUSTED, ErrorType::ResourceExhausted, RetryBehavior::Unspecified];
        yield 'UNIMPLEMENTED → NotImplemented' => [Code::UNIMPLEMENTED, ErrorType::NotImplemented, RetryBehavior::Unspecified];
        yield 'DEADLINE_EXCEEDED → UpstreamTimeout' => [Code::DEADLINE_EXCEEDED, ErrorType::UpstreamTimeout, RetryBehavior::Unspecified];
        yield 'unknown code → Internal' => [9999, ErrorType::Internal, RetryBehavior::Unspecified];
    }

    #[DataProvider('grpcCodeMatrix')]
    public function testMapsGrpcCodeToHandlerException(
        int $code,
        ErrorType $expectedType,
        RetryBehavior $expectedRetry,
    ): void {
        $exception = self::makeServiceClientException($code, 'wire detail');

        $mapped = HandlerErrorMapper::mapToHandlerException($exception);

        self::assertInstanceOf(HandlerException::class, $mapped);
        self::assertSame($expectedType, $mapped->errorType);
        self::assertSame($expectedRetry, $mapped->retryBehavior);
        self::assertSame($exception, $mapped->getPrevious());
    }

    /**
     * @return iterable<string, array{0: \Throwable, 1: ErrorType, 2: RetryBehavior}>
     */
    public static function mappedExceptions(): iterable
    {
        $execution = new WorkflowExecution('wf-id', 'run-id');

        yield 'non-retryable ApplicationFailure' => [
            new ApplicationFailure('business invariant violated', 'BusinessError', true, EncodedValues::empty()),
            ErrorType::Internal,
            RetryBehavior::NonRetryable,
        ];
        yield 'WorkflowNotFoundException' => [
            new WorkflowNotFoundException(null, $execution),
            ErrorType::NotFound,
            RetryBehavior::Unspecified,
        ];
        yield 'WorkflowException without gRPC cause' => [
            new WorkflowException(null, $execution),
            ErrorType::BadRequest,
            RetryBehavior::Unspecified,
        ];
        yield 'WorkflowFailedException' => [
            new WorkflowFailedException($execution, 'WorkflowType', 1, 0),
            ErrorType::BadRequest,
            RetryBehavior::Unspecified,
        ];
        yield 'WorkflowExecutionAlreadyStartedException' => [
            new WorkflowExecutionAlreadyStartedException($execution, 'WorkflowType'),
            ErrorType::Internal,
            RetryBehavior::NonRetryable,
        ];
    }

    #[DataProvider('mappedExceptions')]
    public function testMapsExceptionToHandlerException(
        \Throwable $cause,
        ErrorType $expectedType,
        RetryBehavior $expectedRetry,
    ): void {
        $mapped = HandlerErrorMapper::mapToHandlerException($cause);

        self::assertInstanceOf(HandlerException::class, $mapped);
        self::assertSame($expectedType, $mapped->errorType);
        self::assertSame($expectedRetry, $mapped->retryBehavior);
        self::assertSame($cause, $mapped->getPrevious());
    }

    public function testWorkflowServiceExceptionUnwrapsTransientGrpcCause(): void
    {
        $grpc = self::makeServiceClientException(Code::UNAVAILABLE, 'frontend unavailable');
        $cause = new WorkflowServiceException(null, new WorkflowExecution('wf-id', 'run-id'), null, $grpc);

        $mapped = HandlerErrorMapper::mapToHandlerException($cause);

        self::assertInstanceOf(HandlerException::class, $mapped);
        self::assertSame(ErrorType::Unavailable, $mapped->errorType);
        self::assertSame(RetryBehavior::Unspecified, $mapped->retryBehavior);
        self::assertTrue($mapped->isRetryable());
        self::assertSame($grpc, $mapped->getPrevious());
    }

    /**
     * @return iterable<string, array{0: \Throwable}>
     */
    public static function unmappedExceptions(): iterable
    {
        yield 'retryable ApplicationFailure' => [
            new ApplicationFailure('transient', 'TransientError', false, EncodedValues::empty()),
        ];
        yield 'RuntimeException' => [new \RuntimeException('boom')];
        yield 'LogicException' => [new \LogicException('boom')];
    }

    #[DataProvider('unmappedExceptions')]
    public function testExceptionIsNotMapped(\Throwable $cause): void
    {
        self::assertNull(HandlerErrorMapper::mapToHandlerException($cause));
    }

    private static function makeServiceClientException(int $code, string $detail): ServiceClientException
    {
        $status = new \stdClass();
        $status->code = $code;
        $status->details = $detail;
        $status->metadata = [];

        return new ServiceClientException($status);
    }
}
