<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Exception;

use Carbon\CarbonInterval;
use Exception;
use Google\Protobuf\Duration;
use Temporal\Nexus\Exception\ErrorType as NexusErrorType;
use Temporal\Nexus\Exception\HandlerException as NexusHandlerException;
use Temporal\Nexus\Exception\OperationException as NexusOperationException;
use Temporal\Nexus\Exception\RetryBehavior as NexusRetryBehavior;
use Temporal\Api\Enums\V1\NexusHandlerErrorRetryBehavior;
use Temporal\Api\Failure\V1\ApplicationFailureInfo;
use Temporal\Api\Failure\V1\Failure;
use Temporal\Api\Failure\V1\NexusOperationFailureInfo;
use Temporal\DataConverter\DataConverter;
use Temporal\DataConverter\EncodedValues;
use Temporal\Exception\Failure\ApplicationErrorCategory;
use Temporal\Exception\Failure\ApplicationFailure;
use Temporal\Exception\Failure\FailureConverter;
use Temporal\Exception\Failure\NexusOperationFailure;
use Temporal\Tests\Unit\AbstractUnit;
use PHPUnit\Framework\Attributes\DataProvider;

final class FailureConverterTestCase extends AbstractUnit
{
    public function testApplicationFailureCanTransferData(): void
    {
        $exception = new ApplicationFailure(
            'message',
            'type',
            true,
            EncodedValues::fromValues(['abc', 123]),
        );

        $failure = FailureConverter::mapExceptionToFailure($exception, DataConverter::createDefault());
        $restoredDetails = EncodedValues::fromPayloads(
            $failure->getApplicationFailureInfo()->getDetails(),
            DataConverter::createDefault(),
        );

        $this->assertSame('abc', $restoredDetails->getValue(0));
        $this->assertSame(123, $restoredDetails->getValue(1));
    }

    public function testStackTraceStringForAdditionalContext(): void
    {
        $trace = FailureConverter::mapExceptionToFailure(
            new Exception(),
            DataConverter::createDefault(),
        )->getStackTrace();

        self::assertStringContainsString(
            'Temporal\Tests\Unit\Exception\FailureConverterTestCase->testStackTraceStringForAdditionalContext()',
            $trace,
        );

        self::assertStringContainsString(
            'PHPUnit\Framework\TestCase->runTest()',
            $trace,
        );
    }

    public function testStackTraceStringForAdditionalContextEvenWhenClassIsNotPresented(): void
    {
        $previous = \ini_get('zend.exception_ignore_args');
        \ini_set('zend.exception_ignore_args', 'Off');

        try {
            $trace = FailureConverter::mapExceptionToFailure(
                call_user_func(fn() => new Exception()),
                DataConverter::createDefault(),
            )->getStackTrace();
        } finally {
            \ini_set('zend.exception_ignore_args', $previous);
        }

        self::assertStringContainsString(
            '[internal function]',
            $trace,
        );

        if (\PHP_VERSION_ID < 80400) {
            self::assertStringContainsString(
                'Temporal\Tests\Unit\Exception\FailureConverterTestCase->Temporal\Tests\Unit\Exception\{closure}()',
                $trace,
            );
        } else {
            self::assertStringContainsString(
                'Temporal\Tests\Unit\Exception\FailureConverterTestCase->{closure:Temporal\Tests\Unit\Exception\FailureConverterTestCase::testStackTraceStringForAdditionalContextEvenWhenClassIsNotPresented()',
                $trace,
            );
        }

        self::assertStringContainsString(
            'call_user_func(Closure)',
            $trace,
        );

        self::assertStringContainsString(
            'PHPUnit\Framework\TestCase->runTest()',
            $trace,
        );
    }

    public function testStackTraceStringWithoutExceptionArgs(): void
    {
        $previous = \ini_get('zend.exception_ignore_args');
        \ini_set('zend.exception_ignore_args', 'On');

        try {
            $trace = FailureConverter::mapExceptionToFailure(
                call_user_func(static fn() => new Exception()),
                DataConverter::createDefault(),
            )->getStackTrace();
        } finally {
            \ini_set('zend.exception_ignore_args', $previous);
        }

        self::assertStringContainsString(
            'call_user_func()',
            $trace,
        );
    }

    public function testMapFailureToException(): void
    {
        $converter = DataConverter::createDefault();
        $failure = new Failure();
        $failure->setApplicationFailureInfo($info = new \Temporal\Api\Failure\V1\ApplicationFailureInfo());
        $failure->setStackTrace("test stack trace:\n#1\n#2\n#3");
        // Populate the info
        $info->setType('testType');
        $info->setDetails(EncodedValues::fromValues(['foo', 'bar'], $converter)->toPayloads());
        $info->setNonRetryable(true);
        $info->setNextRetryDelay((new Duration())->setSeconds(13)->setNanos(15_000));

        $exception = FailureConverter::mapFailureToException($failure, $converter);

        $this->assertInstanceOf(ApplicationFailure::class, $exception);
        $this->assertSame('testType', $exception->getType());
        $this->assertTrue($exception->isNonRetryable());
        $this->assertSame(['foo', 'bar'], $exception->getDetails()->getValues());
        // Next retry delay
        $this->assertSame(13, $exception->getNextRetryDelay()->seconds);
        $this->assertSame(15, $exception->getNextRetryDelay()->microseconds);
        $this->assertTrue($exception->hasOriginalStackTrace());
        $this->assertSame("test stack trace:\n#1\n#2\n#3", $exception->getOriginalStackTrace());
    }

    public function testMapExceptionToFailureWithNextRetryDelay(): void
    {
        $converter = DataConverter::createDefault();
        $exception = new ApplicationFailure(
            'message',
            'type',
            true,
            EncodedValues::fromValues(['foo', 'bar'], $converter),
            nextRetryDelay: CarbonInterval::fromString('5 minutes 13 seconds 15 microseconds'),
        );

        $failure = FailureConverter::mapExceptionToFailure($exception, $converter);

        $this->assertSame('type', $failure->getApplicationFailureInfo()->getType());
        $this->assertTrue($failure->getApplicationFailureInfo()->getNonRetryable());
        $this->assertSame(['foo', 'bar'], EncodedValues::fromPayloads(
            $failure->getApplicationFailureInfo()->getDetails(),
            $converter,
        )->getValues());
        $this->assertSame(5 * 60 + 13, $failure->getApplicationFailureInfo()->getNextRetryDelay()->getSeconds());
        $this->assertSame(15_000, $failure->getApplicationFailureInfo()->getNextRetryDelay()->getNanos());
    }

    public function testMapExceptionToFailure(): void
    {
        $converter = DataConverter::createDefault();
        $exception = new ApplicationFailure(
            'message',
            'type',
            true,
        );

        $failure = FailureConverter::mapExceptionToFailure($exception, $converter);

        $this->assertSame('type', $failure->getApplicationFailureInfo()->getType());
        $this->assertTrue($failure->getApplicationFailureInfo()->getNonRetryable());
        $this->assertEmpty($failure->getApplicationFailureInfo()->getDetails());
        $this->assertNull($failure->getApplicationFailureInfo()->getNextRetryDelay());
        $this->assertSame(0, $failure->getApplicationFailureInfo()->getCategory());
    }

    public function testMapAppFailureWithCategory(): void
    {
        $converter = DataConverter::createDefault();
        $exception = new ApplicationFailure(
            'message',
            'type',
            true,
            category: ApplicationErrorCategory::Benign,
        );

        $failure = FailureConverter::mapExceptionToFailure($exception, $converter);
        $newException = FailureConverter::mapFailureToException($failure, $converter);

        self::assertInstanceOf(ApplicationFailure::class, $newException);
        $this->assertSame(ApplicationErrorCategory::Benign, $newException->getApplicationErrorCategory());
    }

    public function testFailureWithoutKnownInfoMapsToRetryableApplicationFailure(): void
    {
        $failure = (new Failure())->setMessage('failure message');

        $exception = FailureConverter::mapFailureToException($failure, DataConverter::createDefault());

        self::assertInstanceOf(ApplicationFailure::class, $exception);
        self::assertSame('failure message', $exception->getOriginalMessage());
        self::assertSame('UnknownFailure: failure message', $exception->getMessage());
        self::assertSame('UnknownFailure', $exception->getType());
        self::assertFalse($exception->isNonRetryable());
        self::assertNull($exception->getPrevious());
    }

    public function testFailureWithoutKnownInfoKeepsItsCause(): void
    {
        $failure = (new Failure())->setCause(
            (new Failure())
                ->setMessage('cause message')
                ->setApplicationFailureInfo((new ApplicationFailureInfo())->setType('CauseType')),
        );

        $previous = FailureConverter::mapFailureToException($failure, DataConverter::createDefault())->getPrevious();

        self::assertInstanceOf(ApplicationFailure::class, $previous);
        self::assertSame('cause message', $previous->getOriginalMessage());
        self::assertSame('CauseType: cause message', $previous->getMessage());
        self::assertSame('CauseType', $previous->getType());
    }

    public function testApplicationFailureKeepsCauseWithoutKnownInfo(): void
    {
        $cause = (new Failure())->setMessage('cause message');
        $failure = (new Failure())
            ->setMessage('failure message')
            ->setApplicationFailureInfo((new ApplicationFailureInfo())->setType('OriginalType'))
            ->setCause($cause);

        $exception = FailureConverter::mapFailureToException($failure, DataConverter::createDefault());
        $previous = $exception->getPrevious();

        self::assertInstanceOf(ApplicationFailure::class, $exception);
        self::assertSame('failure message', $exception->getOriginalMessage());
        self::assertSame('OriginalType: failure message', $exception->getMessage());
        self::assertSame('OriginalType', $exception->getType());
        self::assertInstanceOf(ApplicationFailure::class, $previous);
        self::assertSame('cause message', $previous->getOriginalMessage());
        self::assertSame('UnknownFailure: cause message', $previous->getMessage());
        self::assertSame('UnknownFailure', $previous->getType());
    }

    /** @return iterable<string, array{0: NexusErrorType, 1: NexusRetryBehavior, 2: int}> */
    public static function nexusHandlerRoundTripMatrix(): iterable
    {
        $protoMap = [
            NexusRetryBehavior::Unspecified->value => NexusHandlerErrorRetryBehavior::NEXUS_HANDLER_ERROR_RETRY_BEHAVIOR_UNSPECIFIED,
            NexusRetryBehavior::Retryable->value => NexusHandlerErrorRetryBehavior::NEXUS_HANDLER_ERROR_RETRY_BEHAVIOR_RETRYABLE,
            NexusRetryBehavior::NonRetryable->value => NexusHandlerErrorRetryBehavior::NEXUS_HANDLER_ERROR_RETRY_BEHAVIOR_NON_RETRYABLE,
        ];

        foreach (NexusErrorType::cases() as $type) {
            foreach (NexusRetryBehavior::cases() as $retry) {
                yield "{$type->value} + {$retry->value}" => [$type, $retry, $protoMap[$retry->value]];
            }
        }
    }

    #[DataProvider('nexusHandlerRoundTripMatrix')]
    public function testNexusHandlerExceptionRoundTrip(
        NexusErrorType $type,
        NexusRetryBehavior $retry,
        int $expectedProtoRetry,
    ): void {
        $original = NexusHandlerException::create($type, 'wire round-trip', null, $retry);
        $converter = DataConverter::createDefault();

        $failure = FailureConverter::mapExceptionToFailure($original, $converter);
        $restored = FailureConverter::mapFailureToException($failure, $converter);

        self::assertSame('wire round-trip', $failure->getMessage());
        self::assertSame($type->value, $failure->getNexusHandlerFailureInfo()->getType());
        self::assertSame($expectedProtoRetry, $failure->getNexusHandlerFailureInfo()->getRetryBehavior());
        self::assertInstanceOf(NexusHandlerException::class, $restored);
        self::assertSame("wire round-trip\nStackTrace:\n" . $failure->getStackTrace(), $restored->getMessage());
        self::assertSame($type, $restored->errorType);
        self::assertSame($type->value, $restored->rawErrorType);
        self::assertSame($retry, $restored->retryBehavior);
        self::assertSame($original->isRetryable(), $restored->isRetryable());
    }

    public function testNexusHandlerExceptionKeepsUnknownRawErrorType(): void
    {
        $converter = DataConverter::createDefault();
        $original = NexusHandlerException::create('CUSTOM_TYPE', 'handler exploded');

        $failure = FailureConverter::mapExceptionToFailure($original, $converter);
        $restored = FailureConverter::mapFailureToException($failure, $converter);

        self::assertSame('CUSTOM_TYPE', $failure->getNexusHandlerFailureInfo()->getType());
        self::assertInstanceOf(NexusHandlerException::class, $restored);
        self::assertSame(NexusErrorType::Unknown, $restored->errorType);
        self::assertSame('CUSTOM_TYPE', $restored->rawErrorType);
        self::assertSame(
            'CUSTOM_TYPE',
            FailureConverter::mapExceptionToFailure($restored, $converter)->getNexusHandlerFailureInfo()->getType(),
        );
    }

    public function testNexusOperationExceptionFailedProducesTaggedApplicationFailure(): void
    {
        $e = NexusOperationException::failed('user rejected the request');

        $failure = FailureConverter::mapExceptionToFailure($e, DataConverter::createDefault());

        self::assertFalse($failure->hasNexusHandlerFailureInfo());
        self::assertTrue($failure->hasApplicationFailureInfo());
        self::assertSame('OperationError', $failure->getApplicationFailureInfo()->getType());
        self::assertTrue($failure->getApplicationFailureInfo()->getNonRetryable());
        self::assertSame('user rejected the request', $failure->getMessage());
    }

    public function testNexusOperationExceptionCanceledProducesCanceledFailure(): void
    {
        $e = NexusOperationException::canceled('user canceled');

        $failure = FailureConverter::mapExceptionToFailure($e, DataConverter::createDefault());

        self::assertTrue($failure->hasCanceledFailureInfo());
        self::assertFalse($failure->hasApplicationFailureInfo());
        self::assertSame('user canceled', $failure->getMessage());
    }

    public function testNexusOperationFailureRoundTrip(): void
    {
        $converter = DataConverter::createDefault();
        $original = new NexusOperationFailure('operation failed', 7, 'endpoint-1', 'SvcA', 'op-b', 'token-c');

        $failure = FailureConverter::mapExceptionToFailure($original, $converter);
        $restored = FailureConverter::mapFailureToException($failure, $converter);

        $info = $failure->getNexusOperationExecutionFailureInfo();
        self::assertSame(7, $info->getScheduledEventId());
        self::assertSame('endpoint-1', $info->getEndpoint());
        self::assertSame('SvcA', $info->getService());
        self::assertSame('op-b', $info->getOperation());
        self::assertSame('token-c', $info->getOperationToken());
        self::assertInstanceOf(NexusOperationFailure::class, $restored);
        self::assertSame(7, $restored->getScheduledEventId());
        self::assertSame('endpoint-1', $restored->getEndpoint());
        self::assertSame('SvcA', $restored->getService());
        self::assertSame('op-b', $restored->getOperation());
        self::assertSame('token-c', $restored->getOperationToken());
    }

    public function testNexusOperationFailureInfoFallsBackToDeprecatedOperationId(): void
    {
        $info = new NexusOperationFailureInfo();
        $info->setOperationId('legacy-id');

        $failure = new Failure();
        $failure->setMessage('legacy');
        $failure->setNexusOperationExecutionFailureInfo($info);

        $exception = FailureConverter::mapFailureToException($failure, DataConverter::createDefault());

        self::assertInstanceOf(NexusOperationFailure::class, $exception);
        self::assertSame('legacy-id', $exception->getOperationToken());
    }

    public function testNexusOperationFailurePreservesCauseChain(): void
    {
        $causeInfo = new ApplicationFailureInfo();
        $causeInfo->setType('OperationError');
        $causeInfo->setNonRetryable(true);
        $cause = new Failure();
        $cause->setMessage('handler said no');
        $cause->setApplicationFailureInfo($causeInfo);

        $info = new NexusOperationFailureInfo();
        $info->setEndpoint('ep');
        $info->setService('svc');
        $info->setOperation('op');

        $failure = new Failure();
        $failure->setMessage('nexus op failure');
        $failure->setNexusOperationExecutionFailureInfo($info);
        $failure->setCause($cause);

        $exception = FailureConverter::mapFailureToException($failure, DataConverter::createDefault());

        self::assertInstanceOf(NexusOperationFailure::class, $exception);
        self::assertInstanceOf(ApplicationFailure::class, $exception->getPrevious());
        self::assertSame('OperationError', $exception->getPrevious()->getType());
    }
}
