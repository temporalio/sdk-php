<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Nexus;

use Google\Rpc\Code;
use PHPUnit\Framework\Attributes\DataProvider;
use Temporal\DataConverter\EncodedValues;
use Temporal\Exception\Client\ServiceClientException;
use Temporal\Exception\Failure\ApplicationFailure;
use Temporal\Nexus\Attribute\AsyncOperation;
use Temporal\Nexus\Attribute\Operation;
use Temporal\Nexus\Attribute\Service;
use Temporal\Nexus\Exception\ErrorType;
use Temporal\Nexus\Exception\HandlerException;
use Temporal\Nexus\Exception\OperationException;
use Temporal\Nexus\Exception\RetryBehavior;
use Spiral\Attributes\AttributeReader;
use Temporal\Internal\Declaration\Prototype\NexusServiceCollection;
use Temporal\Internal\Declaration\Reader\NexusServiceReader;
use Temporal\Nexus\Handler\OperationCancelDetails;
use Temporal\Nexus\Handler\OperationContext;
use Temporal\Nexus\Handler\OperationHandlerInterface;
use Temporal\Nexus\Handler\OperationStartDetails;
use Temporal\Nexus\Handler\OperationStartResult;
use Temporal\Nexus\Link;
use Temporal\Nexus\Nexus;
use Temporal\Nexus\OperationInfo;
use Temporal\Nexus\OperationState;
use Temporal\Api\Nexus\V1\CancelOperationRequest;
use Temporal\Api\Nexus\V1\Link as ProtoLink;
use Temporal\Api\Nexus\V1\Request;
use Temporal\Api\Nexus\V1\StartOperationRequest;
use Temporal\DataConverter\DataConverter;
use Temporal\DataConverter\DataConverterInterface;
use Temporal\Nexus\NexusOperationContext;
use PHPUnit\Framework\Attributes\CoversClass;
use Temporal\Internal\Nexus\NexusTaskHandler;
use Temporal\Tests\Unit\AbstractUnit;
use Temporal\Worker\Environment\Environment;
use Temporal\Tests\Nexus\Support\ExceptionAssertions;
use Temporal\Worker\Environment\EnvironmentInterface;

#[Service]
interface TestGreetingService
{
    #[Operation]
    public function sayHello(string $name): string;

    #[AsyncOperation(resultType: 'string', input: 'string')]
    public function asyncOp(): GreetingAsyncOpHandler;

    #[Operation]
    public function richCauseFailingOp(string $input): string;

    #[AsyncOperation(resultType: 'string', input: 'string')]
    public function cancelableOp(): GreetingCancelableOpHandler;

    #[Operation]
    public function grpcFailingOp(string $input): string;

    #[Operation]
    public function appFailureOp(string $input): string;

    #[Operation]
    public function genericFailingOp(string $input): string;
}

class TestGreetingServiceImpl implements TestGreetingService
{
    /** @var array<string, string> */
    public static array $capturedStartHeaders = [];

    /** @var array<string, string> */
    public static array $capturedCancelHeaders = [];

    public static ?\DateTimeImmutable $capturedStartDeadline = null;
    public static ?\DateTimeImmutable $capturedCancelDeadline = null;
    public static ?string $capturedStartNamespace = null;
    public static ?string $capturedStartTaskQueue = null;
    public static ?OperationStartDetails $capturedStartDetails = null;

    public function sayHello(string $name): string
    {
        $context = Nexus::getCurrentOperationContext();
        self::$capturedStartHeaders = $context->headers->all();
        self::$capturedStartDeadline = $context->deadline;
        if (Nexus::getCurrentContext()->operation !== null) {
            self::$capturedStartNamespace = Nexus::getOperationContext()->namespace;
            self::$capturedStartTaskQueue = Nexus::getOperationContext()->taskQueue;
        }
        return "Hello, {$name}!";
    }

    public function asyncOp(): GreetingAsyncOpHandler
    {
        return new GreetingAsyncOpHandler();
    }

    public function richCauseFailingOp(string $input): string
    {
        throw OperationException::failed(
            'outer-failure',
            new ApplicationFailure(
                'inner-detail',
                'CustomBusinessType',
                false,
                EncodedValues::fromValues(['marker']),
            ),
        );
    }

    public function cancelableOp(): GreetingCancelableOpHandler
    {
        return new GreetingCancelableOpHandler();
    }

    public function grpcFailingOp(string $input): string
    {
        $status = new \stdClass();
        $status->code = Code::NOT_FOUND;
        $status->details = 'workflow vanished';
        $status->metadata = [];
        throw new ServiceClientException($status);
    }

    public function appFailureOp(string $input): string
    {
        throw new ApplicationFailure('business invariant violated', 'BusinessError', true, EncodedValues::empty());
    }

    public function genericFailingOp(string $input): string
    {
        throw new \RuntimeException('something blew up');
    }
}

final class GreetingAsyncOpHandler implements OperationHandlerInterface
{
    public function start(
        OperationContext $context,
        OperationStartDetails $details,
        mixed $param,
    ): OperationStartResult {
        TestGreetingServiceImpl::$capturedStartDetails = $details;
        Nexus::getCurrentOperationContext()->links->add(
            new Link('http://example.com/workflow/123', 'temporal.workflow'),
        );
        return OperationStartResult::async(new OperationInfo('op-token-123', OperationState::Running));
    }

    public function cancel(
        OperationContext $context,
        OperationCancelDetails $details,
    ): void {}
}

final class GreetingCancelableOpHandler implements OperationHandlerInterface
{
    public function start(
        OperationContext $context,
        OperationStartDetails $details,
        mixed $param,
    ): OperationStartResult {
        return OperationStartResult::async(new OperationInfo('cancel-token-456', OperationState::Running));
    }

    public function cancel(
        OperationContext $context,
        OperationCancelDetails $details,
    ): void {
        TestGreetingServiceImpl::$capturedCancelHeaders = Nexus::getCurrentOperationContext()->headers->all();
        TestGreetingServiceImpl::$capturedCancelDeadline = Nexus::getCurrentOperationContext()->deadline;
        if ($details->operationToken === 'unknown') {
            throw HandlerException::create(ErrorType::NotFound, 'Not found');
        }
    }
}

#[CoversClass(NexusTaskHandler::class)]
final class NexusTaskHandlerTestCase extends AbstractUnit
{
    use ExceptionAssertions;

    private NexusTaskHandler $handler;
    private DataConverterInterface $dataConverter;
    private EnvironmentInterface $env;

    public function testStartSyncOperation(): void
    {
        $request = $this->buildStartRequest('TestGreetingService', 'sayHello', 'World');

        $response = $this->handler->handleStartOperation($request, new NexusOperationContext());

        $startResp = $response->getStartOperation();
        self::assertTrue($startResp->hasSyncSuccess());
        self::assertSame(
            'Hello, World!',
            $this->dataConverter->fromPayload($startResp->getSyncSuccess()->getPayload(), 'string'),
        );
    }

    public function testStartAsyncOperation(): void
    {
        $request = $this->buildStartRequest('TestGreetingService', 'asyncOp', 'input');

        $response = $this->handler->handleStartOperation($request, new NexusOperationContext());

        $startResp = $response->getStartOperation();
        self::assertTrue($startResp->hasAsyncSuccess());
        $asyncResp = $startResp->getAsyncSuccess();
        self::assertSame('op-token-123', $asyncResp->getOperationToken());
        $links = $asyncResp->getLinks();
        self::assertCount(1, $links);
        self::assertSame('http://example.com/workflow/123', $links[0]->getUrl());
        self::assertSame('temporal.workflow', $links[0]->getType());
    }

    public function testStartPassesRequestDetailsToHandler(): void
    {
        $link = new ProtoLink();
        $link->setUrl('http://caller.example.com/resource/1');
        $link->setType('caller.resource');
        $request = $this->buildStartRequest('TestGreetingService', 'asyncOp', 'input');
        $request->getStartOperation()
            ->setCallback('http://callback.example.com/complete')
            ->setCallbackHeader(['Authorization' => 'Bearer token'])
            ->setLinks([$link]);

        $this->handler->handleStartOperation($request, new NexusOperationContext());

        self::assertEquals(
            new OperationStartDetails(
                requestId: 'test-request-id',
                callbackUrl: 'http://callback.example.com/complete',
                callbackHeaders: ['Authorization' => 'Bearer token'],
                links: [new Link('http://caller.example.com/resource/1', 'caller.resource')],
            ),
            TestGreetingServiceImpl::$capturedStartDetails,
        );
    }

    public function testStartOperationPropagatesOperationExceptionCauseChain(): void
    {
        $request = $this->buildStartRequest('TestGreetingService', 'richCauseFailingOp', 'input');

        $e = self::assertThrown(
            OperationException::class,
            fn() => $this->handler->handleStartOperation($request, new NexusOperationContext()),
        );
        self::assertSame('outer-failure', $e->getMessage());
        $cause = $e->getPrevious();
        self::assertInstanceOf(ApplicationFailure::class, $cause);
        self::assertSame('CustomBusinessType', $cause->getType());
        self::assertSame('inner-detail', $cause->getOriginalMessage());
        self::assertSame('marker', $cause->getDetails()->getValue(0, 'string'));
    }

    public function testStartOperationWithUnknownServiceIsNotFound(): void
    {
        $request = $this->buildStartRequest('NonExistentService', 'op', 'input');

        $e = self::assertThrown(
            HandlerException::class,
            fn() => $this->handler->handleStartOperation($request, new NexusOperationContext()),
        );
        self::assertSame(ErrorType::NotFound, $e->errorType);
        self::assertSame("Unrecognized service 'NonExistentService'", $e->getMessage());
    }

    public static function failingOperations(): iterable
    {
        yield 'gRPC exception' => ['grpcFailingOp', ErrorType::NotFound, RetryBehavior::Unspecified, ServiceClientException::class];
        yield 'non-retryable ApplicationFailure' => ['appFailureOp', ErrorType::Internal, RetryBehavior::NonRetryable, ApplicationFailure::class];
        yield 'generic exception' => ['genericFailingOp', ErrorType::Internal, RetryBehavior::Unspecified, \RuntimeException::class];
    }

    /**
     * @param class-string<\Throwable> $previousClass
     */
    #[DataProvider('failingOperations')]
    public function testStartOperationMapsThrowableToHandlerException(
        string $operation,
        ErrorType $errorType,
        RetryBehavior $retryBehavior,
        string $previousClass,
    ): void {
        $request = $this->buildStartRequest('TestGreetingService', $operation, 'input');

        $e = self::assertThrown(
            HandlerException::class,
            fn() => $this->handler->handleStartOperation($request, new NexusOperationContext()),
        );
        self::assertSame($errorType, $e->errorType);
        self::assertSame($retryBehavior, $e->retryBehavior);
        self::assertInstanceOf($previousClass, $e->getPrevious());
    }

    public function testStartOperationPropagatesHeadersAndDeadlineToContext(): void
    {
        $request = $this->buildStartRequest('TestGreetingService', 'sayHello', 'World');
        $request->setHeader(['X-Nexus-Trace-Id' => 'trace-2', 'Request-Timeout' => '30s']);

        $before = new \DateTimeImmutable();
        $this->handler->handleStartOperation($request, new NexusOperationContext());
        $after = new \DateTimeImmutable();

        $headers = TestGreetingServiceImpl::$capturedStartHeaders;
        \ksort($headers);
        self::assertSame(['request-timeout' => '30s', 'x-nexus-trace-id' => 'trace-2'], $headers);
        self::assertDeadlineAfter(30, $before, $after, TestGreetingServiceImpl::$capturedStartDeadline);
    }

    public function testStartOperationUsesWireNamespaceAndTaskQueue(): void
    {
        $request = $this->buildStartRequest('TestGreetingService', 'sayHello', 'World');
        $operationContext = new NexusOperationContext();
        $operationContext->namespace = 'wire-ns';
        $operationContext->taskQueue = 'wire-tq';

        $this->handler->handleStartOperation($request, $operationContext);

        self::assertSame('wire-ns', TestGreetingServiceImpl::$capturedStartNamespace);
        self::assertSame('wire-tq', TestGreetingServiceImpl::$capturedStartTaskQueue);
    }

    public function testStartOperationHasNoNamespaceAndTaskQueueWhenWireAbsent(): void
    {
        $request = $this->buildStartRequest('TestGreetingService', 'sayHello', 'World');

        $this->handler->handleStartOperation($request, new NexusOperationContext());

        self::assertNull(TestGreetingServiceImpl::$capturedStartNamespace);
        self::assertNull(TestGreetingServiceImpl::$capturedStartTaskQueue);
    }

    public function testCancelOperationPropagatesHeadersAndDeadlineToContext(): void
    {
        $request = $this->buildCancelRequest('TestGreetingService', 'cancelableOp', 'cancel-token-456', [
            'X-Nexus-Trace-Id' => 'trace-1',
            'Request-Timeout' => '30s',
        ]);

        $before = new \DateTimeImmutable();
        $response = $this->handler->handleCancelOperation($request, new NexusOperationContext());
        $after = new \DateTimeImmutable();

        self::assertTrue($response->hasCancelOperation());
        $headers = TestGreetingServiceImpl::$capturedCancelHeaders;
        \ksort($headers);
        self::assertSame(['request-timeout' => '30s', 'x-nexus-trace-id' => 'trace-1'], $headers);
        self::assertDeadlineAfter(30, $before, $after, TestGreetingServiceImpl::$capturedCancelDeadline);
    }

    public function testCancelOperationHasNoDeadlineWithoutRequestTimeout(): void
    {
        $request = $this->buildCancelRequest('TestGreetingService', 'cancelableOp', 'cancel-token-456');

        $this->handler->handleCancelOperation($request, new NexusOperationContext());

        self::assertNull(TestGreetingServiceImpl::$capturedCancelDeadline);
    }

    public static function failingCancels(): iterable
    {
        yield 'handler exception' => ['TestGreetingService', 'cancelableOp', 'unknown', ErrorType::NotFound, RetryBehavior::Unspecified];
        yield 'unknown service' => ['NonExistentService', 'op', 'token', ErrorType::NotFound, RetryBehavior::Unspecified];
        yield 'empty token' => ['TestGreetingService', 'cancelableOp', '', ErrorType::BadRequest, RetryBehavior::NonRetryable];
    }

    #[DataProvider('failingCancels')]
    public function testCancelOperationFailsWithHandlerException(
        string $service,
        string $operation,
        string $token,
        ErrorType $errorType,
        RetryBehavior $retryBehavior,
    ): void {
        $request = $this->buildCancelRequest($service, $operation, $token);

        $e = self::assertThrown(
            HandlerException::class,
            fn() => $this->handler->handleCancelOperation($request, new NexusOperationContext()),
        );
        self::assertSame($errorType, $e->errorType);
        self::assertSame($retryBehavior, $e->retryBehavior);
    }

    public static function timeoutHeaders(): iterable
    {
        yield 'absent' => [[], null];
        yield 'malformed' => [['Request-Timeout' => 'not-a-duration'], null];
        yield 'empty' => [['Request-Timeout' => ''], null];
        yield 'operation timeout only' => [['Operation-Timeout' => '30s'], null];
        yield 'request timeout' => [['Request-Timeout' => '30s'], 30];
        yield 'lower-case request timeout' => [['request-timeout' => '15s'], 15];
        yield 'request timeout wins over operation timeout' => [['Request-Timeout' => '5s', 'Operation-Timeout' => '120s'], 5];
    }

    /**
     * @param array<string, string> $headers
     */
    #[DataProvider('timeoutHeaders')]
    public function testDeadlineFromHeaders(array $headers, ?int $seconds): void
    {
        $before = new \DateTimeImmutable();
        $deadline = NexusTaskHandler::deadlineFromHeaders($headers);
        $after = new \DateTimeImmutable();

        if ($seconds === null) {
            self::assertNull($deadline);
            return;
        }
        self::assertDeadlineAfter($seconds, $before, $after, $deadline);
    }

    protected function setUp(): void
    {
        $this->dataConverter = DataConverter::createDefault();
        $this->env = new Environment();

        TestGreetingServiceImpl::$capturedStartHeaders = [];
        TestGreetingServiceImpl::$capturedCancelHeaders = [];
        TestGreetingServiceImpl::$capturedStartDeadline = null;
        TestGreetingServiceImpl::$capturedCancelDeadline = null;
        TestGreetingServiceImpl::$capturedStartNamespace = null;
        TestGreetingServiceImpl::$capturedStartTaskQueue = null;
        TestGreetingServiceImpl::$capturedStartDetails = null;

        $reader = new NexusServiceReader(new AttributeReader());
        $instance = new TestGreetingServiceImpl();
        $collection = new NexusServiceCollection();
        $collection->add($reader->fromClass($instance::class)->withInstance($instance), false);

        $this->handler = new NexusTaskHandler($collection, $this->dataConverter, $this->env);
    }

    private static function assertDeadlineAfter(
        int $seconds,
        \DateTimeImmutable $before,
        \DateTimeImmutable $after,
        ?\DateTimeImmutable $deadline,
    ): void {
        self::assertNotNull($deadline);
        $interval = new \DateInterval("PT{$seconds}S");
        self::assertGreaterThanOrEqual($before->add($interval), $deadline);
        self::assertLessThanOrEqual($after->add($interval), $deadline);
    }

    private function buildStartRequest(string $service, string $operation, string $input): Request
    {
        $startReq = new StartOperationRequest();
        $startReq->setService($service);
        $startReq->setOperation($operation);
        $startReq->setRequestId('test-request-id');
        $startReq->setPayload($this->dataConverter->toPayload($input));

        $request = new Request();
        $request->setStartOperation($startReq);
        return $request;
    }

    /**
     * @param array<string, string> $headers
     */
    private function buildCancelRequest(string $service, string $operation, string $token, array $headers = []): Request
    {
        $cancelReq = new CancelOperationRequest();
        $cancelReq->setService($service);
        $cancelReq->setOperation($operation);
        $cancelReq->setOperationToken($token);

        $request = new Request();
        $request->setCancelOperation($cancelReq);
        $request->setHeader($headers);
        return $request;
    }
}
