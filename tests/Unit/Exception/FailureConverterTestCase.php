<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Exception;

use Carbon\CarbonInterval;
use Exception;
use Google\Protobuf\Duration;
use PHPUnit\Framework\Attributes\DataProvider;
use Temporal\Api\Failure\V1\ApplicationFailureInfo;
use Temporal\Api\Failure\V1\Failure;
use Temporal\Api\Failure\V1\NexusHandlerFailureInfo;
use Temporal\Api\Failure\V1\NexusOperationFailureInfo;
use Temporal\DataConverter\DataConverter;
use Temporal\DataConverter\EncodedValues;
use Temporal\Exception\Failure\ApplicationErrorCategory;
use Temporal\Exception\Failure\ApplicationFailure;
use Temporal\Exception\Failure\FailureConverter;
use Temporal\Tests\Unit\AbstractUnit;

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

    public static function provideFailuresWithoutKnownInfo(): iterable
    {
        yield 'no info' => [new Failure()];
        yield 'nexus operation info' => [
            (new Failure())->setNexusOperationExecutionFailureInfo(new NexusOperationFailureInfo()),
        ];
        yield 'nexus handler info' => [
            (new Failure())->setNexusHandlerFailureInfo(new NexusHandlerFailureInfo()),
        ];
    }

    #[DataProvider('provideFailuresWithoutKnownInfo')]
    public function testFailureWithoutKnownInfoMapsToRetryableApplicationFailure(Failure $failure): void
    {
        $failure->setMessage('failure message');

        $exception = FailureConverter::mapFailureToException($failure, DataConverter::createDefault());

        self::assertInstanceOf(ApplicationFailure::class, $exception);
        self::assertSame('failure message', $exception->getOriginalMessage());
        self::assertSame('UnknownFailure: failure message', $exception->getMessage());
        self::assertSame('UnknownFailure', $exception->getType());
        self::assertFalse($exception->isNonRetryable());
        self::assertNull($exception->getPrevious());
    }

    #[DataProvider('provideFailuresWithoutKnownInfo')]
    public function testFailureWithoutKnownInfoKeepsItsCause(Failure $failure): void
    {
        $failure->setCause(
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

    #[DataProvider('provideFailuresWithoutKnownInfo')]
    public function testApplicationFailureKeepsCauseWithoutKnownInfo(Failure $cause): void
    {
        $cause->setMessage('cause message');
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
}
