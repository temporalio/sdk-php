<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Router;

use PHPUnit\Framework\Attributes\DataProvider;
use Psr\Log\NullLogger;
use React\Promise\Deferred;
use Spiral\Attributes\AttributeReader;
use Temporal\Activity\ActivityInfo;
use Temporal\Activity\ActivityType;
use Temporal\DataConverter\DataConverter;
use Temporal\DataConverter\EncodedValues;
use Temporal\DataConverter\ValuesInterface;
use Temporal\Exception\Client\ActivityCanceledException;
use Temporal\Exception\ExceptionInterceptorInterface;
use Temporal\Interceptor\ActivityOutbound\GetInfoInput;
use Temporal\Interceptor\ActivityOutboundCallsInterceptor;
use Temporal\Interceptor\SimplePipelineProvider;
use Temporal\Interceptor\Trait\ActivityOutboundCallsInterceptorTrait;
use Temporal\Internal\Declaration\Reader\ActivityReader;
use Temporal\Internal\Marshaller\Mapper\AttributeMapperFactory;
use Temporal\Internal\Marshaller\Marshaller;
use Temporal\Internal\Queue\QueueInterface;
use Temporal\Internal\ServiceContainer;
use Temporal\Internal\Transport\ClientInterface;
use Temporal\Internal\Transport\Router\InvokeActivity;
use Temporal\Internal\Transport\Router\InvokeLocalActivity;
use Temporal\Tests\Unit\AbstractUnit;
use Temporal\Worker\Environment\EnvironmentInterface;
use Temporal\Worker\LoopInterface;
use Temporal\Worker\Transport\Command\Server\ServerRequest;
use Temporal\Worker\Transport\Command\Server\TickInfo;
use Temporal\Worker\Transport\RPCConnectionInterface;

final class InvokeActivityGetInfoInterceptorTestCase extends AbstractUnit
{
    /**
     * @return iterable<string, array{class-string<InvokeActivity>}>
     */
    public static function routes(): iterable
    {
        yield 'activity' => [InvokeActivity::class];
        yield 'local activity' => [InvokeLocalActivity::class];
    }

    /**
     * @param class-string<InvokeActivity> $route
     */
    #[DataProvider('routes')]
    public function testFirstInterceptorWrapsTheSecondOne(string $route): void
    {
        $result = $this->runActivity(
            'GetInfoActivity.ReadId',
            [self::idSuffix('-first'), self::idSuffix('-second')],
            route: $route,
        );

        self::assertSame('id-second-first', $result);
    }

    public function testChangedInfoDoesNotLeakIntoTheNextCall(): void
    {
        $result = $this->runActivity('GetInfoActivity.ReadIdTwice', [self::idSuffix('-changed')]);

        self::assertSame('id-changed', $result);
    }

    public function testHeartbeatUsesTheOriginalTaskToken(): void
    {
        $sentToken = null;
        $rpc = $this->createMock(RPCConnectionInterface::class);
        $rpc->method('call')->willReturnCallback(
            static function (string $method, array $payload) use (&$sentToken): array {
                $sentToken = \base64_decode($payload['taskToken']);
                return [];
            },
        );

        $result = $this->runActivity(
            'GetInfoActivity.Heartbeat',
            [self::change(static function (ActivityInfo $info): void {
                $info->taskToken = 'changed-token';
            })],
            $rpc,
        );

        self::assertSame('changed-token', $result);
        self::assertSame('original-token', $sentToken);
    }

    public function testCancellationExceptionUsesTheOriginalInfo(): void
    {
        $rpc = $this->createMock(RPCConnectionInterface::class);
        $rpc->method('call')->willReturn(['canceled' => true]);

        $error = $this->runActivity('GetInfoActivity.Heartbeat', [self::idSuffix('-changed')], $rpc);

        self::assertInstanceOf(ActivityCanceledException::class, $error);
        self::assertSame('id', $error->getActivityId());
    }

    public function testActivityIsFoundByTheOriginalType(): void
    {
        $result = $this->runActivity(
            'GetInfoActivity.ReadId',
            [self::change(static function (ActivityInfo $info): void {
                $info->type = new ActivityType();
            })],
        );

        self::assertSame('id', $result);
    }

    public function testResultUsesTheSerializationContextOfTheOriginalInfo(): void
    {
        $values = $this->invoke(
            'GetInfoActivity.ReadId',
            [self::change(static function (ActivityInfo $info): void {
                $info->taskQueue = 'changed-queue';
            })],
        );

        self::assertInstanceOf(EncodedValues::class, $values);
        self::assertSame('original-queue', $values->getSerializationContext()?->taskQueue);
    }

    private static function idSuffix(string $suffix): ActivityOutboundCallsInterceptor
    {
        return self::change(static function (ActivityInfo $info) use ($suffix): void {
            $info->id .= $suffix;
        });
    }

    private static function change(\Closure $change): ActivityOutboundCallsInterceptor
    {
        return new class($change) implements ActivityOutboundCallsInterceptor {
            use ActivityOutboundCallsInterceptorTrait;

            public function __construct(
                private readonly \Closure $change,
            ) {}

            public function getInfo(GetInfoInput $input, callable $next): ActivityInfo
            {
                $info = $next($input);
                ($this->change)($info);

                return $info;
            }
        };
    }

    /**
     * @param list<ActivityOutboundCallsInterceptor> $interceptors
     * @param class-string<InvokeActivity> $route
     */
    private function runActivity(
        string $activity,
        array $interceptors,
        ?RPCConnectionInterface $rpc = null,
        string $route = InvokeActivity::class,
    ): mixed {
        $result = $this->invoke($activity, $interceptors, $rpc, $route);

        return $result instanceof ValuesInterface ? $result->getValue(0) : $result;
    }

    /**
     * @param list<ActivityOutboundCallsInterceptor> $interceptors
     * @param class-string<InvokeActivity> $route
     */
    private function invoke(
        string $activity,
        array $interceptors,
        ?RPCConnectionInterface $rpc = null,
        string $route = InvokeActivity::class,
    ): ValuesInterface|\Throwable|null {
        $converter = DataConverter::createDefault();
        $provider = new SimplePipelineProvider($interceptors);
        $router = new $route(
            $this->createServices($converter, $provider),
            $rpc ?? $this->createMock(RPCConnectionInterface::class),
            $provider,
        );

        $resolver = new Deferred();
        $router->handle($this->createRequest($activity), [], $resolver);

        $result = null;
        $store = static function (ValuesInterface|\Throwable $value) use (&$result): void {
            $result = $value;
        };
        $resolver->promise()->then($store, $store);

        return $result;
    }

    private function createRequest(string $activity): ServerRequest
    {
        return new ServerRequest(
            'InvokeActivity',
            new TickInfo(new \DateTimeImmutable()),
            [
                'name' => $activity,
                'info' => [
                    'TaskToken' => \base64_encode('original-token'),
                    'ActivityType' => ['Name' => $activity],
                    'ActivityID' => 'id',
                    'TaskQueue' => 'original-queue',
                    'WorkflowExecution' => ['ID' => 'workflow-id', 'RunID' => 'run-id'],
                ],
            ],
            EncodedValues::empty(),
        );
    }

    private function createServices(DataConverter $converter, SimplePipelineProvider $provider): ServiceContainer
    {
        $services = new ServiceContainer(
            $this->createMock(LoopInterface::class),
            $this->createMock(EnvironmentInterface::class),
            $this->createMock(ClientInterface::class),
            new AttributeReader(),
            $this->createMock(QueueInterface::class),
            new Marshaller(new AttributeMapperFactory(new AttributeReader())),
            $converter,
            $this->createMock(ExceptionInterceptorInterface::class),
            $provider,
            new NullLogger(),
        );

        foreach ((new ActivityReader(new AttributeReader()))->fromClass(GetInfoActivity::class) as $prototype) {
            $services->activities->add($prototype);
        }

        return $services;
    }
}
