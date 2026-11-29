<?php

declare(strict_types=1);

namespace Temporal\Tests\Acceptance\Extra\DataConverter\FailureConverter;

use PHPUnit\Framework\Attributes\Test;
use Temporal\Activity\ActivityInterface;
use Temporal\Activity\ActivityMethod;
use Temporal\Activity\ActivityOptions;
use Temporal\Api\Enums\V1\EventType;
use Temporal\Api\Failure\V1\Failure;
use Temporal\Client\WorkflowClientInterface;
use Temporal\Client\WorkflowStubInterface;
use Temporal\Common\RetryOptions;
use Temporal\DataConverter\DataConverter;
use Temporal\DataConverter\DataConverterInterface;
use Temporal\DataConverter\EncodedValues;
use Temporal\DataConverter\SerializationContext;
use Temporal\Exception\Client\WorkflowFailedException;
use Temporal\Exception\Failure\ActivityFailure;
use Temporal\Exception\Failure\ApplicationFailure;
use Temporal\Exception\Failure\DefaultFailureConverter;
use Temporal\Exception\Failure\FailureConverterInterface;
use Temporal\Exception\Failure\TemporalFailure;
use Temporal\Tests\Acceptance\App\Attribute\Stub;
use Temporal\Tests\Acceptance\App\TestCase;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

class FailureConverterTest extends TestCase
{
    #[Test]
    public function encodesCommonAttributesOfActivityFailure(
        #[Stub('Extra_DataConverter_FailureConverter_Encoded')]
        WorkflowStubInterface $stub,
        WorkflowClientInterface $client,
    ): void {
        $exception = self::workflowFailure($stub);

        $activityFailure = $exception->getPrevious();
        self::assertInstanceOf(ActivityFailure::class, $activityFailure);
        $failure = $activityFailure->getPrevious();
        self::assertInstanceOf(ApplicationFailure::class, $failure);
        self::assertSame('main error', $failure->getOriginalMessage());
        self::assertSame('cause error', $failure->getPrevious()->getOriginalMessage());

        $failure = self::activityTaskFailure($stub, $client);
        self::assertEncoded('main error', $failure);
        self::assertEncoded('cause error', $failure->getCause());
    }

    #[Test]
    public function encodesCommonAttributesOfWorkflowFailure(
        #[Stub('Extra_DataConverter_FailureConverter_WorkflowEncoded')]
        WorkflowStubInterface $stub,
        WorkflowClientInterface $client,
    ): void {
        $failure = self::workflowFailure($stub)->getPrevious();
        self::assertInstanceOf(ApplicationFailure::class, $failure);
        self::assertSame('main error', $failure->getOriginalMessage());
        self::assertSame('cause error', $failure->getPrevious()->getOriginalMessage());

        $failure = self::workflowExecutionFailure($stub, $client);
        self::assertEncoded('main error', $failure);
        self::assertEncoded('cause error', $failure->getCause());
    }

    #[Test]
    public function mapsCustomExceptionToApplicationFailureDetails(
        #[Stub('Extra_DataConverter_FailureConverter_Custom')]
        WorkflowStubInterface $stub,
    ): void {
        $exception = self::workflowFailure($stub);

        $activityFailure = $exception->getPrevious();
        self::assertInstanceOf(ActivityFailure::class, $activityFailure);
        $failure = $activityFailure->getPrevious();
        self::assertInstanceOf(ApplicationFailure::class, $failure);
        self::assertSame(ExceptionWithContext::class, $failure->getType());
        self::assertSame('custom error', $failure->getOriginalMessage());
        self::assertTrue($failure->isNonRetryable());
        self::assertSame(['user' => 42], $failure->getDetails()->getValue(0, 'array'));
    }

    private static function workflowFailure(WorkflowStubInterface $stub): WorkflowFailedException
    {
        try {
            $stub->getResult(timeout: 10);
        } catch (WorkflowFailedException $e) {
            return $e;
        }

        self::fail('The workflow must fail.');
    }

    private static function activityTaskFailure(WorkflowStubInterface $stub, WorkflowClientInterface $client): Failure
    {
        foreach ($client->getWorkflowHistory($stub->getExecution()) as $event) {
            if ($event->getEventType() === EventType::EVENT_TYPE_ACTIVITY_TASK_FAILED) {
                return $event->getActivityTaskFailedEventAttributes()->getFailure();
            }
        }

        self::fail('The ActivityTaskFailed event is not found.');
    }

    private static function workflowExecutionFailure(
        WorkflowStubInterface $stub,
        WorkflowClientInterface $client,
    ): Failure {
        foreach ($client->getWorkflowHistory($stub->getExecution()) as $event) {
            if ($event->getEventType() === EventType::EVENT_TYPE_WORKFLOW_EXECUTION_FAILED) {
                return $event->getWorkflowExecutionFailedEventAttributes()->getFailure();
            }
        }

        self::fail('The WorkflowExecutionFailed event is not found.');
    }

    private static function assertEncoded(string $message, Failure $failure): void
    {
        self::assertSame('Encoded failure', $failure->getMessage());
        self::assertSame('', $failure->getStackTrace());
        self::assertSame('json/plain', $failure->getEncodedAttributes()->getMetadata()['encoding']);

        $attributes = DataConverter::createDefault()->fromPayload($failure->getEncodedAttributes(), 'array');
        self::assertSame(['message', 'stack_trace'], \array_keys($attributes));
        self::assertSame($message, $attributes['message']);
        self::assertNotSame('', $attributes['stack_trace']);
    }
}

#[WorkflowInterface]
class EncodedWorkflow
{
    #[WorkflowMethod('Extra_DataConverter_FailureConverter_Encoded')]
    public function run()
    {
        yield FailingActivity::stub()->failWithCause();
    }
}

#[WorkflowInterface]
class WorkflowEncodedWorkflow
{
    #[WorkflowMethod('Extra_DataConverter_FailureConverter_WorkflowEncoded')]
    public function run()
    {
        throw FailingActivity::failureWithCause();
    }
}

#[WorkflowInterface]
class CustomWorkflow
{
    #[WorkflowMethod('Extra_DataConverter_FailureConverter_Custom')]
    public function run()
    {
        yield FailingActivity::stub()->failWithContext();
    }
}

#[ActivityInterface(prefix: 'Extra_DataConverter_FailureConverter.')]
class FailingActivity
{
    public static function stub(): object
    {
        return Workflow::newActivityStub(
            self::class,
            ActivityOptions::new()
                ->withStartToCloseTimeout(10)
                ->withRetryOptions(RetryOptions::new()->withMaximumAttempts(1)),
        );
    }

    public static function failureWithCause(): ApplicationFailure
    {
        return new ApplicationFailure(
            message: 'main error',
            type: FeatureFailureConverter::ENCODED_TYPE,
            nonRetryable: true,
            previous: new ApplicationFailure(message: 'cause error', type: 'CauseError', nonRetryable: true),
        );
    }

    #[ActivityMethod]
    public function failWithCause(): never
    {
        throw self::failureWithCause();
    }

    #[ActivityMethod]
    public function failWithContext(): never
    {
        throw new ExceptionWithContext('custom error', ['user' => 42]);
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

final class FeatureFailureConverter implements FailureConverterInterface
{
    public const ENCODED_TYPE = 'Extra_DataConverter_FailureConverter_MainError';

    private readonly DefaultFailureConverter $default;
    private readonly DefaultFailureConverter $encoding;

    public function __construct()
    {
        $this->default = new DefaultFailureConverter();
        $this->encoding = new DefaultFailureConverter(encodeCommonAttributes: true);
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
        if ($e instanceof ApplicationFailure && $e->getType() === self::ENCODED_TYPE) {
            return $this->encoding->exceptionToFailure($e, $converter, $context);
        }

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
