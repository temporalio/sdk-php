<?php

declare(strict_types=1);

namespace Temporal\Tests\Acceptance\Extra\Nexus\Interceptor;

use Carbon\CarbonInterval;
use PHPUnit\Framework\Attributes\Test;
use React\Promise\PromiseInterface;
use Temporal\Client\WorkflowClientInterface;
use Temporal\Client\WorkflowOptions;
use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Exception\Failure\NexusOperationFailure;
use Temporal\Interceptor\NexusOperationInbound\CancelOperationInput;
use Temporal\Interceptor\NexusOperationInbound\StartOperationInput;
use Temporal\Interceptor\NexusOperationInboundCallsInterceptor;
use Temporal\Interceptor\PipelineProvider;
use Temporal\Interceptor\SimplePipelineProvider;
use Temporal\Interceptor\Trait\NexusOperationInboundCallsInterceptorTrait;
use Temporal\Interceptor\Trait\WorkflowOutboundCallsInterceptorTrait;
use Temporal\Interceptor\WorkflowOutboundCalls\ExecuteNexusOperationInput;
use Temporal\Interceptor\WorkflowOutboundCallsInterceptor;
use Temporal\Nexus\Attribute\Operation;
use Temporal\Nexus\Attribute\Service;
use Temporal\Nexus\Attribute\ServiceHandler;
use Temporal\Nexus\Exception\ErrorType;
use Temporal\Nexus\Exception\HandlerException;
use Temporal\Nexus\Handler\OperationStartResult;
use Temporal\Nexus\NexusClient;
use Temporal\Tests\Acceptance\App\Attribute\Worker;
use Temporal\Tests\Acceptance\App\Runtime\State;
use Temporal\Tests\Acceptance\App\TestCase;
use Temporal\Tests\Acceptance\Extra\Nexus\NexusEndpoints;
use Temporal\Tests\Acceptance\Extra\Nexus\NexusHttpClient;
use Temporal\Tests\Acceptance\Extra\Nexus\NexusWorkerOptions;
use Temporal\Workflow;
use Temporal\Workflow\NexusOperationCancellationType;
use Temporal\Workflow\NexusOperationOptions;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[Worker(
    pipelineProvider: [InterceptorTestServices::class, 'interceptors'],
    options: [NexusWorkerOptions::class, 'default'],
)]
class InterceptorTest extends TestCase
{
    public const AUTH_TOKEN = 'super-secret-token';

    #[Test]
    public function startInvokesInterceptorWithValidToken(
        State $state,
        NexusEndpoints $endpoints,
        NexusHttpClient $http,
    ): void {
        $endpoint = $endpoints->register($state->namespace, __NAMESPACE__, 'test-nexus-interceptor');

        [$code, $body, ] = $http->post(
            $endpoint,
            'GreetingService',
            'sayHello',
            'World',
            [AuthInterceptor::AUTH_HEADER => self::AUTH_TOKEN],
        );

        self::assertSame(200, $code, $body);
        self::assertSame('Hello, World! [seen-by-interceptor:sayHello]', \json_decode($body));
    }

    #[Test]
    public function startIsRejectedWithoutAuthToken(
        State $state,
        NexusEndpoints $endpoints,
        NexusHttpClient $http,
    ): void {
        $endpoint = $endpoints->register($state->namespace, __NAMESPACE__, 'test-nexus-interceptor');

        [$code, $body, ] = $http->post($endpoint, 'GreetingService', 'sayHello', 'World');

        self::assertSame(403, $code, $body);
    }

    #[Test]
    public function cancelInvokesInterceptor(
        State $state,
        WorkflowClientInterface $client,
        NexusEndpoints $endpoints,
    ): void {
        WorkerLocalMarker::clearCancel();

        $endpoint = $endpoints->register($state->namespace, __NAMESPACE__, 'test-nexus-interceptor-cancel');
        $handlerWorkflowId = 'cancel-marker-handler-' . \bin2hex(\random_bytes(4));

        $callerStub = $client->newUntypedWorkflowStub(
            'Extra_Nexus_Interceptor_CancelCaller',
            WorkflowOptions::new()
                ->withTaskQueue(__NAMESPACE__)
                ->withWorkflowExecutionTimeout(CarbonInterval::seconds(15)),
        );

        $client->start($callerStub, $endpoint->name, $handlerWorkflowId);
        self::assertSame('cancelled', $callerStub->getResult('string'));

        $handlerStub = $client->newUntypedRunningWorkflowStub($handlerWorkflowId);
        self::assertSame("cancelled:{$handlerWorkflowId}", $handlerStub->getResult('string', timeout: 10));

        self::assertSame('cancel-seen-by-interceptor:longRunning', WorkerLocalMarker::readCancel());
        WorkerLocalMarker::clearCancel();
    }

    #[Test]
    public function everyCallerPathInvokesOutboundInterceptor(
        State $state,
        WorkflowClientInterface $client,
        NexusEndpoints $endpoints,
    ): void {
        $endpoint = $endpoints->register($state->namespace, __NAMESPACE__, 'test-nexus-interceptor-outbound');

        $callerStub = $client->newUntypedWorkflowStub(
            'Extra_Nexus_Interceptor_OutboundCaller',
            WorkflowOptions::new()
                ->withTaskQueue(__NAMESPACE__)
                ->withWorkflowExecutionTimeout(CarbonInterval::seconds(15)),
        );

        $client->start($callerStub, $endpoint->name);

        self::assertSame(
            [
                'echo:intercepted:untyped-start',
                'echo:intercepted:untyped-execute',
                'echo:intercepted:typed',
                'echo:intercepted:facade',
            ],
            $callerStub->getResult('array'),
        );
    }
}

final class WorkerLocalMarker
{
    public const CANCEL_MARKER_FILE = '/tmp/nexus-interceptor-cancel-marker-test-nexus-interceptor-cancel';

    public static ?string $lastSeen = null;

    public static function recordCancel(string $value): void
    {
        \file_put_contents(self::CANCEL_MARKER_FILE, $value);
    }

    public static function readCancel(): ?string
    {
        return \is_file(self::CANCEL_MARKER_FILE)
            ? \file_get_contents(self::CANCEL_MARKER_FILE)
            : null;
    }

    public static function clearCancel(): void
    {
        if (\is_file(self::CANCEL_MARKER_FILE)) {
            \unlink(self::CANCEL_MARKER_FILE);
        }
    }
}

final class AuthInterceptor implements NexusOperationInboundCallsInterceptor
{
    public const AUTH_HEADER = 'authorization';

    public function __construct(private readonly string $authToken) {}

    public function startOperation(StartOperationInput $input, callable $next): OperationStartResult
    {
        if ($input->operationContext->service === 'GreetingService') {
            $this->assertAuthorized($input->operationContext->headers->get(self::AUTH_HEADER));
        }
        return $next($input);
    }

    public function cancelOperation(CancelOperationInput $input, callable $next): void
    {
        if ($input->operationContext->service === 'GreetingService') {
            $this->assertAuthorized($input->operationContext->headers->get(self::AUTH_HEADER));
        }
        $next($input);
    }

    private function assertAuthorized(?string $token): void
    {
        if ($token !== $this->authToken) {
            throw HandlerException::create(ErrorType::Unauthorized, 'Unauthorized');
        }
    }
}

final class LoggingInterceptor implements NexusOperationInboundCallsInterceptor
{
    use NexusOperationInboundCallsInterceptorTrait;

    public function startOperation(StartOperationInput $input, callable $next): OperationStartResult
    {
        WorkerLocalMarker::$lastSeen = "seen-by-interceptor:{$input->operationContext->operation}";
        return $next($input);
    }

    public function cancelOperation(CancelOperationInput $input, callable $next): void
    {
        WorkerLocalMarker::recordCancel("cancel-seen-by-interceptor:{$input->operationContext->operation}");
        $next($input);
    }
}

final class OutboundArgsInterceptor implements WorkflowOutboundCallsInterceptor
{
    use WorkflowOutboundCallsInterceptorTrait;

    public function executeNexusOperation(ExecuteNexusOperationInput $input, callable $next): PromiseInterface
    {
        if ($input->service !== 'OutboundEchoService') {
            return $next($input);
        }
        return $next($input->with(args: ['intercepted:' . $input->args[0]]));
    }
}

class InterceptorTestServices
{
    public static function interceptors(): PipelineProvider
    {
        return new SimplePipelineProvider([
            new AuthInterceptor(InterceptorTest::AUTH_TOKEN),
            new LoggingInterceptor(),
            new OutboundArgsInterceptor(),
        ]);
    }
}

#[Service(name: 'GreetingService')]
interface GreetingService
{
    #[Operation]
    public function sayHello(string $name): string;
}

#[ServiceHandler(GreetingService::class)]
class GreetingServiceHandler
{
    public function sayHello(string $name): string
    {
        $marker = WorkerLocalMarker::$lastSeen ?? 'no-marker';
        return "Hello, {$name}! [{$marker}]";
    }
}

#[Service(name: 'OutboundEchoService')]
interface OutboundEchoService
{
    #[Operation]
    public function echo(string $value): string;
}

#[ServiceHandler(OutboundEchoService::class)]
class OutboundEchoServiceHandler
{
    public function echo(string $value): string
    {
        return "echo:{$value}";
    }
}

#[Service(name: 'InterceptorCancelService')]
interface InterceptorCancelService
{
    #[Operation]
    public function longRunning(string $handlerWorkflowId): string;
}

#[ServiceHandler(InterceptorCancelService::class)]
class InterceptorCancelServiceHandler
{
    public function longRunning(NexusClient $client, string $handlerWorkflowId): OperationStartResult
    {
        return $client->startWorkflow(
            CancelHandlerWorkflow::class,
            WorkflowOptions::new()->withWorkflowId($handlerWorkflowId),
            $handlerWorkflowId,
        );
    }
}

#[WorkflowInterface]
class CancelHandlerWorkflow
{
    #[WorkflowMethod(name: 'Extra_Nexus_Interceptor_CancelHandler')]
    public function handle(string $input)
    {
        try {
            yield Workflow::timer(CarbonInterval::seconds(30));
            return "completed:{$input}";
        } catch (CanceledFailure) {
            return "cancelled:{$input}";
        }
    }
}

#[WorkflowInterface]
class CancelCallerWorkflow
{
    #[WorkflowMethod(name: 'Extra_Nexus_Interceptor_CancelCaller')]
    public function run(string $endpoint, string $handlerWorkflowId)
    {
        $stub = Workflow::newUntypedNexusOperationStub(
            NexusOperationOptions::new()
                ->withEndpoint($endpoint)
                ->withService('InterceptorCancelService')
                ->withScheduleToCloseTimeout(CarbonInterval::seconds(60))
                ->withCancellationType(NexusOperationCancellationType::WaitRequested),
        );

        $started = null;
        $scope = Workflow::async(static function () use ($stub, $handlerWorkflowId, &$started): void {
            $started = $stub->start('longRunning', [$handlerWorkflowId], 'string');
        });

        $handle = yield $started;
        yield Workflow::timer(CarbonInterval::seconds(NexusWorkerOptions::PRE_CANCEL_TIMER_SECONDS));
        $scope->cancel();

        try {
            yield $handle->getResult();
        } catch (NexusOperationFailure $e) {
            if ($e->getPrevious() instanceof CanceledFailure) {
                return 'cancelled';
            }
            throw $e;
        }

        return 'unexpected-completion';
    }
}

#[WorkflowInterface]
class OutboundCallerWorkflow
{
    #[WorkflowMethod(name: 'Extra_Nexus_Interceptor_OutboundCaller')]
    public function run(string $endpoint)
    {
        $options = NexusOperationOptions::new()
            ->withEndpoint($endpoint)
            ->withService('OutboundEchoService')
            ->withScheduleToCloseTimeout(CarbonInterval::seconds(10));

        $untyped = Workflow::newUntypedNexusOperationStub($options);
        $handle = yield $untyped->start('echo', ['untyped-start'], 'string');

        return [
            yield $handle->getResult(),
            yield $untyped->execute('echo', ['untyped-execute'], 'string'),
            yield Workflow::newNexusServiceStub(OutboundEchoService::class, $options)->echo('typed'),
            yield Workflow::executeNexusOperation('echo', ['facade'], $options, 'string'),
        ];
    }
}
