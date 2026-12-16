<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Nexus;

use PHPUnit\Framework\Attributes\CoversClass;
use React\Promise\Deferred;
use Spiral\Attributes\AttributeReader;
use Temporal\DataConverter\DataConverter;
use Temporal\Internal\Declaration\Prototype\NexusServiceCollection;
use Temporal\Internal\Declaration\Reader\NexusServiceReader;
use Temporal\Internal\Marshaller\Mapper\AttributeMapperFactory;
use Temporal\Internal\Marshaller\Marshaller;
use Temporal\Internal\Nexus\NexusTaskHandler;
use Temporal\Internal\Transport\Router\CancelNexusOperation;
use Temporal\Nexus\Attribute\Operation;
use Temporal\Nexus\Attribute\Service;
use Temporal\Nexus\Attribute\ServiceHandler;
use Temporal\Nexus\Handler\OperationCancelDetails;
use Temporal\Nexus\Handler\OperationContext;
use Temporal\Nexus\Handler\OperationHandlerInterface;
use Temporal\Nexus\Handler\OperationStartDetails;
use Temporal\Nexus\Handler\OperationStartResult;
use Temporal\Nexus\Nexus;
use Temporal\Nexus\OperationInfo;
use Temporal\Nexus\OperationState;
use Temporal\Tests\Unit\AbstractUnit;
use Temporal\Worker\Environment\Environment;
use Temporal\Worker\Environment\EnvironmentInterface;
use Temporal\Worker\Transport\Command\Server\ServerRequest;
use Temporal\Worker\Transport\Command\Server\TickInfo;

#[Service(name: 'RouteHeaderService')]
interface RouteHeaderService
{
    #[Operation]
    public function op(string $input): string;
}

final class RouteHeaderOpHandler implements OperationHandlerInterface
{
    public function start(
        OperationContext $context,
        OperationStartDetails $details,
        mixed $param,
    ): OperationStartResult {
        return OperationStartResult::async(new OperationInfo('tok', OperationState::Running));
    }

    public function cancel(
        OperationContext $context,
        OperationCancelDetails $details,
    ): void {
        RouteHeaderServiceImpl::$capturedCancelHeaders = Nexus::getCurrentOperationContext()->headers->all();
    }
}

#[ServiceHandler(RouteHeaderService::class)]
class RouteHeaderServiceImpl
{
    /** @var array<string, string> */
    public static array $capturedCancelHeaders = [];

    public function op(): RouteHeaderOpHandler
    {
        return new RouteHeaderOpHandler();
    }
}

#[CoversClass(CancelNexusOperation::class)]
final class CancelNexusOperationRouteTestCase extends AbstractUnit
{
    use AwaitsNexusPromise;

    private EnvironmentInterface $env;

    protected function setUp(): void
    {
        parent::setUp();
        $this->env = new Environment();
        RouteHeaderServiceImpl::$capturedCancelHeaders = [];
    }

    public function testRouteName(): void
    {
        $route = new CancelNexusOperation($this->buildHandler(), $this->buildMarshaller());

        self::assertSame('CancelNexusOperation', $route->getName());
    }

    public function testForwardsOptionHeadersToHandlerContext(): void
    {
        $route = new CancelNexusOperation($this->buildHandler(), $this->buildMarshaller());
        $request = $this->makeRequest([
            'service' => 'RouteHeaderService',
            'operation' => 'op',
            'operationToken' => 'tok',
            'headers' => [
                'X-Nexus-Trace-Id' => 'trace-1',
                'Authorization' => 'Bearer xyz',
            ],
        ]);

        $deferred = new Deferred();
        $route->handle($request, [], $deferred);

        $this->awaitCancelResult($deferred);
        $headers = RouteHeaderServiceImpl::$capturedCancelHeaders;
        \ksort($headers);
        self::assertSame(['authorization' => 'Bearer xyz', 'x-nexus-trace-id' => 'trace-1'], $headers);
    }

    public function testMissingHeadersResolvesWithEmptyContextHeaders(): void
    {
        $route = new CancelNexusOperation($this->buildHandler(), $this->buildMarshaller());
        $request = $this->makeRequest([
            'service' => 'RouteHeaderService',
            'operation' => 'op',
            'operationToken' => 'tok',
        ]);

        $deferred = new Deferred();
        $route->handle($request, [], $deferred);

        $this->awaitCancelResult($deferred);
        self::assertSame([], RouteHeaderServiceImpl::$capturedCancelHeaders);
    }

    private function buildHandler(): NexusTaskHandler
    {
        $reader = new NexusServiceReader(new AttributeReader());
        $collection = new NexusServiceCollection();
        $prototype = $reader->fromHandler(RouteHeaderServiceImpl::class)->withInstance(new RouteHeaderServiceImpl());
        $collection->add($prototype, false);

        return new NexusTaskHandler($collection, DataConverter::createDefault(), $this->env);
    }

    private function buildMarshaller(): Marshaller
    {
        return new Marshaller(new AttributeMapperFactory(new AttributeReader()));
    }

    /**
     * @param array<string, mixed> $options
     */
    private function makeRequest(array $options): ServerRequest
    {
        return new ServerRequest(
            name: 'CancelNexusOperation',
            info: new TickInfo(new \DateTimeImmutable()),
            options: $options,
        );
    }
}
