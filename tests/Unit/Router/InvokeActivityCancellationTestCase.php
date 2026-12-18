<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Router;

use DateTimeImmutable;
use Psr\Log\NullLogger;
use React\Promise\Deferred;
use Spiral\Attributes\AnnotationReader;
use Spiral\Attributes\AttributeReader;
use Spiral\Attributes\Composite\SelectiveReader;
use Spiral\Attributes\ReaderInterface;
use Temporal\Activity;
use Temporal\DataConverter\DataConverter;
use Temporal\DataConverter\DataConverterInterface;
use Temporal\DataConverter\EncodedValues;
use Temporal\Exception\Client\ActivityCanceledException;
use Temporal\Exception\Client\ActivityCompletionException;
use Temporal\Exception\ExceptionInterceptorInterface;
use Temporal\Exception\Failure\ApplicationFailure;
use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Exception\Failure\FailureConverter;
use Temporal\Interceptor\ActivityInbound\ActivityInput;
use Temporal\Interceptor\ActivityInboundInterceptor;
use Temporal\Interceptor\SimplePipelineProvider;
use Temporal\Internal\Declaration\Reader\ActivityReader;
use Temporal\Internal\Marshaller\Mapper\AttributeMapperFactory;
use Temporal\Internal\Marshaller\Marshaller;
use Temporal\Internal\Queue\QueueInterface;
use Temporal\Internal\ServiceContainer;
use Temporal\Internal\Transport\ClientInterface;
use Temporal\Internal\Transport\Router\InvokeActivity;
use Temporal\Tests\Unit\AbstractUnit;
use Temporal\Worker\Environment\EnvironmentInterface;
use Temporal\Worker\LoopInterface;
use Temporal\Worker\Transport\Command\Server\ServerRequest;
use Temporal\Worker\Transport\Command\Server\TickInfo;
use Temporal\Worker\Transport\RPCConnectionInterface;

final class InvokeActivityCancellationTestCase extends AbstractUnit
{
    public function testCanceledFailureWithoutCancelRequestIsReportedAsFailure(): void
    {
        $error = $this->runActivity('ThrowCanceledFailure');

        self::assertInstanceOf(ApplicationFailure::class, $error);
        self::assertSame(CanceledFailure::class, $error->getType());
        self::assertFalse($error->isNonRetryable());
        self::assertSame('downstream call was canceled', $error->getOriginalMessage());
        self::assertInstanceOf(CanceledFailure::class, $error->getPrevious());

        $failure = FailureConverter::mapExceptionToFailure($error, DataConverter::createDefault());
        self::assertTrue($failure->hasApplicationFailureInfo());
        self::assertFalse($failure->hasCanceledFailureInfo());
    }

    public function testActivityCanceledExceptionWithoutCancelRequestIsReportedAsFailure(): void
    {
        $error = $this->runActivity('ThrowActivityCanceledException');

        self::assertInstanceOf(ApplicationFailure::class, $error);
        self::assertSame(ActivityCanceledException::class, $error->getType());
        self::assertInstanceOf(ActivityCanceledException::class, $error->getPrevious());

        $failure = FailureConverter::mapExceptionToFailure($error, DataConverter::createDefault());
        self::assertTrue($failure->hasApplicationFailureInfo());
        self::assertFalse($failure->hasCanceledFailureInfo());
    }

    public function testCanceledFailureAfterHeartbeatWithoutCancelRequestIsReportedAsFailure(): void
    {
        $error = $this->runActivity('HeartbeatThenThrowCanceledFailure', [['canceled' => false]]);

        self::assertInstanceOf(ApplicationFailure::class, $error);
        self::assertInstanceOf(CanceledFailure::class, $error->getPrevious());
    }

    public function testCanceledFailureAfterCancelRequestIsReportedAsCanceled(): void
    {
        $error = $this->runActivity('HeartbeatThenThrowCanceledFailure', [['canceled' => true]]);

        self::assertInstanceOf(CanceledFailure::class, $error);

        $failure = FailureConverter::mapExceptionToFailure($error, DataConverter::createDefault());
        self::assertTrue($failure->hasCanceledFailureInfo());
    }

    public function testActivityCanceledExceptionFromHeartbeatIsReportedAsCanceled(): void
    {
        $error = $this->runActivity('Heartbeat', [['canceled' => true]]);

        self::assertInstanceOf(ActivityCanceledException::class, $error);

        $failure = FailureConverter::mapExceptionToFailure($error, DataConverter::createDefault());
        self::assertTrue($failure->hasCanceledFailureInfo());
    }

    public function testCancelRequestAfterAnotherReasonIsReportedAsCanceled(): void
    {
        $error = $this->runActivity(
            'HeartbeatTwiceThenThrowCanceledFailure',
            [['paused' => true], ['canceled' => true]],
        );

        self::assertInstanceOf(CanceledFailure::class, $error);
    }

    public function testCancelRequestReceivedByInterceptorIsVisibleToTheHandler(): void
    {
        $error = $this->runActivity(
            'ThrowCanceledFailure',
            [['canceled' => true]],
            [new HeartbeatInterceptor()],
        );

        self::assertInstanceOf(CanceledFailure::class, $error);
    }

    public function testOtherFailuresAreNotAffected(): void
    {
        $error = $this->runActivity('ThrowRuntimeException');

        self::assertInstanceOf(\RuntimeException::class, $error);
        self::assertSame('Failed', $error->getMessage());
    }

    public function testFinalizerReceivesTheOriginalError(): void
    {
        $finalized = null;
        $this->runActivity('ThrowCanceledFailure', finalizer: static function (\Throwable $e) use (&$finalized): void {
            $finalized = $e;
        });

        self::assertInstanceOf(CanceledFailure::class, $finalized);
    }

    /**
     * @param list<array<string, bool>> $heartbeatResponses Responses of the consecutive heartbeats.
     * @param list<ActivityInboundInterceptor> $interceptors
     */
    private function runActivity(
        string $method,
        array $heartbeatResponses = [],
        array $interceptors = [],
        ?\Closure $finalizer = null,
    ): ?\Throwable {
        $rpc = $this->createMock(RPCConnectionInterface::class);
        $rpc->method('call')->willReturnOnConsecutiveCalls(...$heartbeatResponses);

        $converter = DataConverter::createDefault();
        $services = $this->createServices($converter);
        $finalizer === null or $services->activities->addFinalizer($finalizer);

        $router = new InvokeActivity($services, $rpc, new SimplePipelineProvider($interceptors));

        $resolver = new Deferred();
        $router->handle($this->createRequest('CancellationActivity.' . $method), [], $resolver);

        $error = null;
        $resolver->promise()->then(null, static function (\Throwable $e) use (&$error): void {
            $error = $e;
        });

        return $error;
    }

    private function createRequest(string $activity): ServerRequest
    {
        $options = [
            'name' => $activity,
            'info' => [
                'TaskToken' => \base64_encode('token'),
                'ActivityType' => ['Name' => $activity],
                'ActivityID' => '1',
                'WorkflowNamespace' => 'test-namespace',
                'WorkflowExecution' => ['ID' => 'workflow-id', 'RunID' => 'run-id'],
                'TaskQueue' => 'test-task-queue',
                'Attempt' => 1,
            ],
        ];

        return new ServerRequest(
            'InvokeActivity',
            new TickInfo(new DateTimeImmutable()),
            $options,
            EncodedValues::empty(),
        );
    }

    private function createServices(DataConverterInterface $converter): ServiceContainer
    {
        $services = new ServiceContainer(
            $this->createMock(LoopInterface::class),
            $this->createMock(EnvironmentInterface::class),
            $this->createMock(ClientInterface::class),
            $this->createMock(ReaderInterface::class),
            $this->createMock(QueueInterface::class),
            new Marshaller(new AttributeMapperFactory(new AttributeReader())),
            $converter,
            $this->createMock(ExceptionInterceptorInterface::class),
            new SimplePipelineProvider(),
            new NullLogger(),
        );

        $reader = new ActivityReader(new SelectiveReader([new AnnotationReader(), new AttributeReader()]));
        foreach ($reader->fromClass(CancellationActivity::class) as $proto) {
            $services->activities->add($proto);
        }

        return $services;
    }
}

/**
 * Heartbeats before the activity handler is called and ignores the reported reason.
 */
final class HeartbeatInterceptor implements ActivityInboundInterceptor
{
    public function handleActivityInbound(ActivityInput $input, callable $next): mixed
    {
        try {
            Activity::heartbeat('interceptor');
        } catch (ActivityCompletionException) {
            // The handler decides how to react.
        }

        return $next($input);
    }
}
