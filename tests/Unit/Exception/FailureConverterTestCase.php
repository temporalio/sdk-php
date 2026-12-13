<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Exception;

use Carbon\CarbonInterval;
use Exception;
use Google\Protobuf\Duration;
use Temporal\Api\Failure\V1\Failure;
use Temporal\DataConverter\DataConverter;
use Temporal\DataConverter\EncodedValues;
use Temporal\Exception\Failure\ApplicationErrorCategory;
use Temporal\Exception\Failure\ApplicationFailure;
use Temporal\Exception\Failure\FailureConverter;
use Temporal\Tests\Unit\AbstractUnit;

final class FailureConverterTestCase extends AbstractUnit
{
    #[\Testo\Test]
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

        \Testo\Assert::same($restoredDetails->getValue(0), 'abc');
        \Testo\Assert::same($restoredDetails->getValue(1), 123);
    }

    #[\Testo\Test]
    public function testStackTraceStringForAdditionalContext(): void
    {
        $trace = FailureConverter::mapExceptionToFailure(
            new Exception(),
            DataConverter::createDefault(),
        )->getStackTrace();

        \Testo\Assert::string($trace)->contains('Temporal\Tests\Unit\Exception\FailureConverterTestCase->testStackTraceStringForAdditionalContext()')->contains('Testo\Core\Internal\DefaultTestHandler->__invoke(Testo\Core\Context\TestInfo)');
    }

    #[\Testo\Test]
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

        \Testo\Assert::string($trace)->contains('[internal function]');

        if (\PHP_VERSION_ID < 80400) {
            \Testo\Assert::string($trace)->contains('Temporal\Tests\Unit\Exception\FailureConverterTestCase->Temporal\Tests\Unit\Exception\{closure}()');
        } else {
            \Testo\Assert::string($trace)->contains('Temporal\Tests\Unit\Exception\FailureConverterTestCase->{closure:Temporal\Tests\Unit\Exception\FailureConverterTestCase::testStackTraceStringForAdditionalContextEvenWhenClassIsNotPresented()');
        }

        \Testo\Assert::string($trace)->contains('call_user_func(Closure)')->contains('Testo\Core\Internal\DefaultTestHandler->__invoke(Testo\Core\Context\TestInfo)');
    }

    #[\Testo\Test]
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

        \Testo\Assert::string($trace)->contains('call_user_func()');
    }

    #[\Testo\Test]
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

        \Testo\Assert::instanceOf($exception, ApplicationFailure::class);
        \Testo\Assert::same($exception->getType(), 'testType');
        \Testo\Assert::true($exception->isNonRetryable());
        \Testo\Assert::same($exception->getDetails()->getValues(), ['foo', 'bar']);
        // Next retry delay
        \Testo\Assert::same($exception->getNextRetryDelay()->seconds, 13);
        \Testo\Assert::same($exception->getNextRetryDelay()->microseconds, 15);
        \Testo\Assert::true($exception->hasOriginalStackTrace());
        \Testo\Assert::same($exception->getOriginalStackTrace(), "test stack trace:\n#1\n#2\n#3");
    }

    #[\Testo\Test]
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

        \Testo\Assert::same($failure->getApplicationFailureInfo()->getType(), 'type');
        \Testo\Assert::true($failure->getApplicationFailureInfo()->getNonRetryable());
        \Testo\Assert::same(EncodedValues::fromPayloads(
            $failure->getApplicationFailureInfo()->getDetails(),
            $converter,
        )->getValues(), ['foo', 'bar']);
        \Testo\Assert::same($failure->getApplicationFailureInfo()->getNextRetryDelay()->getSeconds(), 5 * 60 + 13);
        \Testo\Assert::same($failure->getApplicationFailureInfo()->getNextRetryDelay()->getNanos(), 15_000);
    }

    #[\Testo\Test]
    public function testMapExceptionToFailure(): void
    {
        $converter = DataConverter::createDefault();
        $exception = new ApplicationFailure(
            'message',
            'type',
            true,
        );

        $failure = FailureConverter::mapExceptionToFailure($exception, $converter);

        \Testo\Assert::same($failure->getApplicationFailureInfo()->getType(), 'type');
        \Testo\Assert::true($failure->getApplicationFailureInfo()->getNonRetryable());
        \Testo\Assert::null($failure->getApplicationFailureInfo()->getDetails());
        \Testo\Assert::null($failure->getApplicationFailureInfo()->getNextRetryDelay());
        \Testo\Assert::same($failure->getApplicationFailureInfo()->getCategory(), 0);
    }

    #[\Testo\Test]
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

        \Testo\Assert::instanceOf($newException, ApplicationFailure::class);
        \Testo\Assert::same($newException->getApplicationErrorCategory(), ApplicationErrorCategory::Benign);
    }
}
