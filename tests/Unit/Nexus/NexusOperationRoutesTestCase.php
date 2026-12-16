<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Nexus;

use PHPUnit\Framework\Attributes\DataProvider;
use Spiral\Attributes\AttributeReader;
use Temporal\Internal\Declaration\Prototype\NexusServiceCollection;
use Temporal\Internal\Declaration\Reader\NexusServiceReader;
use Temporal\Internal\Marshaller\Mapper\AttributeMapperFactory;
use Temporal\Internal\Marshaller\Marshaller;
use Temporal\Nexus\Attribute\Operation;
use Temporal\Nexus\Attribute\Service;
use Temporal\Nexus\Attribute\ServiceHandler;
use Temporal\Nexus\Exception\ErrorType as NexusErrorType;
use Temporal\Nexus\Exception\HandlerException as NexusHandlerException;
use Temporal\Nexus\Exception\OperationException;
use Temporal\Nexus\Handler\OperationCancelDetails;
use Temporal\Nexus\Handler\OperationContext;
use Temporal\Nexus\Handler\OperationHandlerInterface;
use Temporal\Nexus\Handler\OperationStartDetails;
use Temporal\Nexus\Handler\OperationStartResult;
use Temporal\Nexus\Link;
use Temporal\Nexus\Nexus;
use React\Promise\Deferred;
use Temporal\DataConverter\DataConverter;
use Temporal\DataConverter\EncodedValues;
use Temporal\Internal\Nexus\NexusTaskHandler;
use Temporal\Internal\Transport\Router\CancelNexusOperation;
use Temporal\Internal\Transport\Router\InvokeNexusOperation;
use PHPUnit\Framework\Attributes\CoversClass;
use Temporal\Tests\Nexus\Support\ExceptionAssertions;
use Temporal\Tests\Unit\AbstractUnit;
use Temporal\Worker\Transport\Command\Client\CommandResponse;
use Temporal\Worker\Transport\Command\Server\ServerRequest;
use Temporal\Worker\Transport\Command\Server\TickInfo;

#[Service(name: 'EchoService')]
interface EchoServiceInterface
{
    #[Operation]
    public function echo(string $input): string;

    #[Operation]
    public function asyncEcho(string $input): string;

    #[Operation]
    public function failOp(string $input): string;

    #[Operation]
    public function cancelOp(string $input): string;

    #[Operation]
    public function cancelThrowsOp(string $input): string;

    #[Operation]
    public function echoWithLinks(string $input): string;

    #[Operation]
    public function reportCallerLinks(string $input): string;

    #[Operation]
    public function pollCancellation(string $input): string;

    #[Operation]
    public function reportHeaders(string $input): string;

    #[Operation]
    public function reportRequestId(string $input): string;

    #[Operation]
    public function reportEndpoint(string $input): string;

    #[Operation]
    public function waitForDeadline(string $input): string;
}

final class EchoAsyncHandler implements OperationHandlerInterface
{
    public function start(
        OperationContext $context,
        OperationStartDetails $details,
        mixed $param,
    ): OperationStartResult {
        return OperationStartResult::async('async-token-' . $param);
    }

    public function cancel(
        OperationContext $context,
        OperationCancelDetails $details,
    ): void {}
}

final class EchoCancelRecordingHandler implements OperationHandlerInterface
{
    public function __construct(
        private readonly EchoServiceImpl $service,
    ) {}

    public function start(
        OperationContext $context,
        OperationStartDetails $details,
        mixed $param,
    ): OperationStartResult {
        return OperationStartResult::async('cancel-token-' . $param);
    }

    public function cancel(
        OperationContext $context,
        OperationCancelDetails $details,
    ): void {
        $this->service->canceledTokens[] = $details->operationToken;
    }
}

final class EchoCancelThrowsHandler implements OperationHandlerInterface
{
    public function start(
        OperationContext $context,
        OperationStartDetails $details,
        mixed $param,
    ): OperationStartResult {
        return OperationStartResult::async('cancel-throws-token-' . $param);
    }

    public function cancel(
        OperationContext $context,
        OperationCancelDetails $details,
    ): void {
        throw new \RuntimeException("cancel routine blew up for {$details->operationToken}");
    }
}

#[ServiceHandler(EchoServiceInterface::class)]
class EchoServiceImpl
{
    /** @var string[] */
    public array $canceledTokens = [];

    public function echo(string $input): string
    {
        return "echo:{$input}";
    }

    public function asyncEcho(): EchoAsyncHandler
    {
        return new EchoAsyncHandler();
    }

    public function failOp(string $input): string
    {
        throw OperationException::failed("fail:{$input}");
    }

    public function cancelOp(): EchoCancelRecordingHandler
    {
        return new EchoCancelRecordingHandler($this);
    }

    public function cancelThrowsOp(): EchoCancelThrowsHandler
    {
        return new EchoCancelThrowsHandler();
    }

    public function echoWithLinks(string $input): string
    {
        Nexus::getCurrentOperationContext()->links->add(
            new Link('http://test.local/resource/1', 'test.Resource'),
            new Link('http://test.local/resource/2', 'test.Resource'),
        );
        return "linked:{$input}";
    }

    public function reportCallerLinks(string $input): string
    {
        $parts = [];
        foreach (Nexus::getStartDetails()->links as $link) {
            $parts[] = "{$link->uri}|{$link->type}";
        }
        return \implode(';', $parts);
    }

    public function pollCancellation(string $input): string
    {
        $context = Nexus::getCurrentOperationContext();
        return \json_encode([
            'cancelled' => $context->isMethodCancelled(),
            'reason' => $context->getMethodCancellationReason(),
            'deadline' => $context->deadline?->format(\DATE_ATOM),
        ], \JSON_THROW_ON_ERROR);
    }

    public function reportRequestId(string $input): string
    {
        return Nexus::getStartDetails()->requestId;
    }

    public function reportEndpoint(string $input): string
    {
        return Nexus::getInfo()->endpoint;
    }

    public function waitForDeadline(string $input): string
    {
        $context = Nexus::getCurrentOperationContext();
        $before = $context->isMethodCancelled();
        \usleep(250_000);
        return \sprintf(
            'before=%s;after=%s',
            \json_encode($before),
            \json_encode($context->isMethodCancelled()),
        );
    }

    public function reportHeaders(string $input): string
    {
        $parts = [];
        foreach (Nexus::getCurrentOperationContext()->headers->all() as $name => $value) {
            $parts[] = "{$name}={$value}";
        }
        return \implode(';', $parts);
    }
}

#[CoversClass(InvokeNexusOperation::class)]
#[CoversClass(CancelNexusOperation::class)]
final class NexusOperationRoutesTestCase extends AbstractUnit
{
    use AwaitsNexusPromise;
    use ExceptionAssertions;

    private InvokeNexusOperation $invokeRoute;
    private CancelNexusOperation $cancelRoute;
    private DataConverter $dataConverter;
    private EchoServiceImpl $serviceImpl;

    public function testInvokeRouteName(): void
    {
        self::assertSame('InvokeNexusOperation', $this->invokeRoute->getName());
    }

    public function testSyncOperation(): void
    {
        $reply = $this->invoke(['operation' => 'echo'], 'hello');

        self::assertSame(['async' => false], $reply->getOptions());
        self::assertSame('echo:hello', $this->decodePayload($reply));
    }

    public function testAsyncOperationReturnsTokenInReplyOptions(): void
    {
        $reply = $this->invoke(['operation' => 'asyncEcho'], 'test');

        self::assertSame(['async' => true, 'token' => 'async-token-test'], $reply->getOptions());
        self::assertNull($reply->getPayloads());
    }

    public function testHandlerAddedLinksAreSerializedIntoReplyOptions(): void
    {
        $reply = $this->invoke(['operation' => 'echoWithLinks'], 'hi');

        self::assertSame(
            [
                'async' => false,
                'links' => [
                    ['url' => 'http://test.local/resource/1', 'type' => 'test.Resource'],
                    ['url' => 'http://test.local/resource/2', 'type' => 'test.Resource'],
                ],
            ],
            $reply->getOptions(),
        );
    }

    public function testOperationFailurePropagatesOperationException(): void
    {
        $this->expectException(OperationException::class);
        $this->expectExceptionMessage('fail:reason');
        $this->invoke(['operation' => 'failOp'], 'reason');
    }

    public static function unknownTargets(): iterable
    {
        yield 'unknown service' => ['UnknownService', 'op', "Unrecognized service 'UnknownService'"];
        yield 'unknown operation' => [
            'EchoService',
            'nonExistent',
            "Service 'EchoService' has no operation 'nonExistent'",
        ];
    }

    #[DataProvider('unknownTargets')]
    public function testUnknownTargetIsNotFound(string $service, string $operation, string $message): void
    {
        $e = self::assertThrown(
            NexusHandlerException::class,
            fn() => $this->invoke(['service' => $service, 'operation' => $operation], 'input'),
        );
        self::assertSame(NexusErrorType::NotFound, $e->errorType);
        self::assertSame($message, $e->getMessage());
    }

    public function testRequestHeadersSurfaceOnHandlerContext(): void
    {
        $reply = $this->invoke([
            'operation' => 'reportHeaders',
            'headers' => ['Authorization' => 'Bearer token123'],
        ], 'test');

        self::assertSame('authorization=Bearer token123', $this->decodePayload($reply));
    }

    public function testEndpointReachesTheHandler(): void
    {
        $reply = $this->invoke(['operation' => 'reportEndpoint', 'namespace' => 'default', 'taskQueue' => 'tq', 'endpoint' => 'greeting-endpoint'], 'x');

        self::assertSame('greeting-endpoint', $this->decodePayload($reply));
    }

    public static function requestIds(): iterable
    {
        yield 'zero' => ['0'];
        yield 'text' => ['req-42'];
    }

    #[DataProvider('requestIds')]
    public function testRequestIdReachesTheHandlerUnchanged(string $requestId): void
    {
        $reply = $this->invoke(['operation' => 'reportRequestId', 'requestId' => $requestId], 'x');

        self::assertSame($requestId, $this->decodePayload($reply));
    }

    public function testCallerLinksPropagateFromOptionsToHandler(): void
    {
        $reply = $this->invoke([
            'operation' => 'reportCallerLinks',
            'links' => [
                ['url' => 'https://caller.test/one', 'type' => 'example.one'],
                ['url' => 'https://caller.test/two', 'type' => 'example.two'],
            ],
        ], 'ignored');

        self::assertSame(
            'https://caller.test/one|example.one;https://caller.test/two|example.two',
            $this->decodePayload($reply),
        );
    }

    public function testAbsentLinksMeansEmptyList(): void
    {
        $reply = $this->invoke(['operation' => 'reportCallerLinks'], 'x');

        self::assertSame('', $this->decodePayload($reply));
    }

    public static function malformedLinks(): iterable
    {
        yield 'link without type' => [
            [
                ['url' => 'https://ok.test/a', 'type' => 'ok'],
                ['url' => 'https://missing-type.test/b'],
            ],
            'Nexus link at index 1 has missing or empty "type"',
        ];
        yield 'links are not a list' => ['not-a-list', 'Nexus links must be an array, got string'];
    }

    #[DataProvider('malformedLinks')]
    public function testMalformedCallerLinksRejectRequest(mixed $links, string $message): void
    {
        $e = self::assertThrown(
            NexusHandlerException::class,
            fn() => $this->invoke(['operation' => 'reportCallerLinks', 'links' => $links], 'x'),
        );
        self::assertSame(NexusErrorType::BadRequest, $e->errorType);
        self::assertSame($message, $e->getMessage());
    }

    public function testDeadlineCancelsTheRunningHandler(): void
    {
        $reply = $this->invoke([
            'operation' => 'waitForDeadline',
            'headers' => ['Request-Timeout' => '200ms'],
        ], 'x');

        self::assertSame('before=false;after=true', $this->decodePayload($reply));
    }

    public function testHandlerSeesNoCancellationBeforeDeadline(): void
    {
        $result = $this->pollCancellation('3600s');

        self::assertFalse($result['cancelled']);
        self::assertNull($result['reason']);
    }

    public function testCancelOperation(): void
    {
        $deferred = new Deferred();
        $this->cancelRoute->handle($this->makeCancelRequest('EchoService', 'cancelOp', 'my-token'), [], $deferred);

        $this->awaitCancelResult($deferred);
        self::assertSame(['my-token'], $this->serviceImpl->canceledTokens);
    }

    public function testCancelUnknownServiceIsNotFound(): void
    {
        $deferred = new Deferred();
        $this->cancelRoute->handle($this->makeCancelRequest('UnknownService', 'op', 'token'), [], $deferred);

        $e = self::assertThrown(NexusHandlerException::class, fn() => $this->await($deferred));
        self::assertSame(NexusErrorType::NotFound, $e->errorType);
    }

    public function testCancelHandlerThrowingIsConvertedToHandlerError(): void
    {
        $deferred = new Deferred();
        $this->cancelRoute->handle($this->makeCancelRequest('EchoService', 'cancelThrowsOp', 'boom-token'), [], $deferred);

        $e = self::assertThrown(NexusHandlerException::class, fn() => $this->await($deferred));
        self::assertSame(NexusErrorType::Internal, $e->errorType);
        self::assertInstanceOf(\RuntimeException::class, $e->getPrevious());
        self::assertSame('cancel routine blew up for boom-token', $e->getPrevious()->getMessage());
    }

    protected function setUp(): void
    {
        $this->dataConverter = DataConverter::createDefault();
        $this->serviceImpl = new EchoServiceImpl();

        $reader = new NexusServiceReader(new AttributeReader());
        $repository = new NexusServiceCollection();
        $repository->add($reader->fromHandler($this->serviceImpl::class)->withInstance($this->serviceImpl), false);

        $taskHandler = new NexusTaskHandler($repository, $this->dataConverter);
        $marshaller = new Marshaller(new AttributeMapperFactory(new AttributeReader()));
        $this->invokeRoute = new InvokeNexusOperation(
            $taskHandler,
            $this->dataConverter,
            $marshaller,
        );
        $this->cancelRoute = new CancelNexusOperation($taskHandler, $marshaller);
    }

    /**
     * @param array<string, mixed> $options
     */
    private function invoke(array $options, string $input): CommandResponse
    {
        $request = new ServerRequest(
            name: 'InvokeNexusOperation',
            info: new TickInfo(new \DateTimeImmutable()),
            options: $options + ['service' => 'EchoService', 'requestId' => 'req-1'],
            payloads: EncodedValues::fromValues([$input], $this->dataConverter),
        );
        $deferred = new Deferred();
        $this->invokeRoute->handle($request, [], $deferred);
        return $this->awaitReply($deferred);
    }

    /**
     * @return array{cancelled: bool, reason: ?string, deadline: ?string}
     */
    private function pollCancellation(string $requestTimeout): array
    {
        $reply = $this->invoke([
            'operation' => 'pollCancellation',
            'headers' => ['Request-Timeout' => $requestTimeout],
        ], 'x');

        return \json_decode($this->decodePayload($reply), true, 512, \JSON_THROW_ON_ERROR);
    }

    private function decodePayload(CommandResponse $reply): string
    {
        $payloads = $reply->getPayloads();
        self::assertNotNull($payloads);
        return $payloads->getValue(0, 'string');
    }

    private function makeCancelRequest(string $service, string $operation, string $token): ServerRequest
    {
        return new ServerRequest(
            name: 'CancelNexusOperation',
            info: new TickInfo(new \DateTimeImmutable()),
            options: [
                'service' => $service,
                'operation' => $operation,
                'operationToken' => $token,
            ],
        );
    }
}
