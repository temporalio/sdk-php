<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Exception;

use Temporal\Api\Common\V1\Payload;
use Temporal\Api\Enums\V1\TimeoutType;
use Temporal\Api\Failure\V1\ApplicationFailureInfo;
use Temporal\Api\Failure\V1\Failure;
use Temporal\DataConverter\DataConverter;
use Temporal\DataConverter\DataConverterInterface;
use Temporal\DataConverter\EncodedValues;
use Temporal\DataConverter\SerializationContext;
use Temporal\DataConverter\WorkflowSerializationContext;
use Temporal\Exception\Failure\ApplicationFailure;
use Temporal\Exception\Failure\DefaultFailureConverter;
use Temporal\Exception\Failure\FailureConverter;
use Temporal\Exception\Failure\FailureConverterInterface;
use Temporal\Exception\Failure\TemporalFailure;
use Temporal\Exception\Failure\TimeoutFailure;
use Temporal\Tests\Unit\AbstractUnit;

final class DefaultFailureConverterTestCase extends AbstractUnit
{
    public function testEncodeCommonAttributesMovesMessageAndStackTraceToPayload(): void
    {
        $exception = self::exceptionWithCause();
        $converter = DataConverter::createDefault();
        $plain = (new DefaultFailureConverter())->exceptionToFailure($exception, $converter);

        $failure = (new DefaultFailureConverter(encodeCommonAttributes: true))->exceptionToFailure($exception, $converter);

        self::assertEncoded($plain, $failure);
        self::assertEncoded($plain->getCause(), $failure->getCause());
    }

    public function testFailureMessageIsTheOriginalMessage(): void
    {
        $converter = DataConverter::createDefault();

        $application = (new DefaultFailureConverter())->exceptionToFailure(self::exceptionWithCause(), $converter);
        $timeout = (new DefaultFailureConverter())->exceptionToFailure(
            new TimeoutFailure('timeout error', EncodedValues::empty(), TimeoutType::TIMEOUT_TYPE_START_TO_CLOSE),
            $converter,
        );

        self::assertSame('main error', $application->getMessage());
        self::assertSame('cause error', $application->getCause()->getMessage());
        self::assertSame('timeout error', $timeout->getMessage());
    }

    public function testOriginalMessageSurvivesTheRoundTrip(): void
    {
        $converter = DataConverter::createDefault();
        $exception = self::exceptionWithCause();

        $decoded = (new DefaultFailureConverter())->failureToException(
            (new DefaultFailureConverter())->exceptionToFailure($exception, $converter),
            $converter,
        );

        self::assertInstanceOf(ApplicationFailure::class, $decoded);
        self::assertSame('main error', $decoded->getOriginalMessage());
        self::assertSame('cause error', $decoded->getPrevious()->getOriginalMessage());
    }

    public function testDecodeRestoresMessageAndStackTrace(): void
    {
        $exception = self::exceptionWithCause();
        $converter = DataConverter::createDefault();
        $plainException = (new DefaultFailureConverter())->failureToException(
            (new DefaultFailureConverter())->exceptionToFailure($exception, $converter),
            $converter,
        );
        $encoded = (new DefaultFailureConverter(encodeCommonAttributes: true))->exceptionToFailure($exception, $converter);

        $decodedException = (new DefaultFailureConverter())->failureToException($encoded, $converter);

        self::assertSame($plainException->getMessage(), $decodedException->getMessage());
        self::assertSame($plainException->getOriginalStackTrace(), $decodedException->getOriginalStackTrace());
        self::assertSame($plainException->getPrevious()->getMessage(), $decodedException->getPrevious()->getMessage());
        self::assertSame(
            $plainException->getPrevious()->getOriginalStackTrace(),
            $decodedException->getPrevious()->getOriginalStackTrace(),
        );
        self::assertSame($encoded, $decodedException->getFailure());
        self::assertSame('Encoded failure', $encoded->getMessage());
        self::assertSame('', $encoded->getStackTrace());
    }

    public function testDecodedExceptionIsSentBackInEncodedForm(): void
    {
        $converter = DataConverter::createDefault();
        $encoded = (new DefaultFailureConverter(encodeCommonAttributes: true))
            ->exceptionToFailure(self::exceptionWithCause(), $converter);
        $decodedException = (new DefaultFailureConverter())->failureToException($encoded, $converter);

        $failure = (new DefaultFailureConverter())->exceptionToFailure($decodedException, $converter);

        self::assertSame($encoded, $failure);
        self::assertSame('Encoded failure', $failure->getMessage());
        self::assertSame('', $failure->getStackTrace());
    }

    public function testUndecodableAttributesKeepTheFailureMessage(): void
    {
        $failure = (new Failure())
            ->setMessage('Encoded failure')
            ->setApplicationFailureInfo(new ApplicationFailureInfo())
            ->setEncodedAttributes(
                (new Payload())->setMetadata(['encoding' => 'binary/encrypted'])->setData('secret'),
            );

        $exception = (new DefaultFailureConverter())->failureToException($failure, DataConverter::createDefault());

        self::assertInstanceOf(ApplicationFailure::class, $exception);
        self::assertSame('Encoded failure', $exception->getOriginalMessage());
        self::assertFalse($exception->hasOriginalStackTrace());
    }

    public function testStaticFacadeUsesTheFailureConverterOfTheDataConverter(): void
    {
        $converter = DataConverter::createDefault()
            ->withFailureConverter(new ContextFailureConverter())
            ->withSerializationContext(new WorkflowSerializationContext('default', 'workflow-id'));

        $failure = FailureConverter::mapExceptionToFailure(new ExceptionWithContext('boom', ['user' => 42]), $converter);
        $exception = FailureConverter::mapFailureToException($failure, $converter);

        self::assertSame(ExceptionWithContext::class, $failure->getApplicationFailureInfo()->getType());
        self::assertTrue($failure->getApplicationFailureInfo()->getNonRetryable());
        self::assertInstanceOf(ApplicationFailure::class, $exception);
        self::assertSame(['user' => 42], $exception->getDetails()->getValue(0, 'array'));
    }

    private static function assertEncoded(Failure $plain, Failure $encoded): void
    {
        self::assertSame('Encoded failure', $encoded->getMessage());
        self::assertSame('', $encoded->getStackTrace());
        self::assertSame('json/plain', $encoded->getEncodedAttributes()->getMetadata()['encoding']);
        self::assertSame(
            ['message' => $plain->getMessage(), 'stack_trace' => $plain->getStackTrace()],
            DataConverter::createDefault()->fromPayload($encoded->getEncodedAttributes(), 'array'),
        );
    }

    private static function exceptionWithCause(): ApplicationFailure
    {
        return new ApplicationFailure(
            message: 'main error',
            type: 'MainError',
            nonRetryable: true,
            previous: new ApplicationFailure(message: 'cause error', type: 'CauseError', nonRetryable: true),
        );
    }
}

final class ExceptionWithContext extends \RuntimeException
{
    public function __construct(
        string $message,
        public readonly array $context,
    ) {
        parent::__construct($message);
    }
}

final class ContextFailureConverter implements FailureConverterInterface
{
    private readonly DefaultFailureConverter $default;

    public function __construct()
    {
        $this->default = new DefaultFailureConverter();
    }

    public function failureToException(
        Failure $failure,
        DataConverterInterface $converter,
        ?SerializationContext $context = null,
    ): TemporalFailure {
        return $this->default->failureToException($failure, $converter, $context);
    }

    public function exceptionToFailure(
        \Throwable $e,
        DataConverterInterface $converter,
        ?SerializationContext $context = null,
    ): Failure {
        if ($e instanceof ExceptionWithContext) {
            $e = new ApplicationFailure(
                $e->getMessage(),
                $e::class,
                true,
                EncodedValues::fromValues([$e->context]),
                $e->getPrevious(),
            );
        }

        return $this->default->exceptionToFailure($e, $converter, $context);
    }
}
