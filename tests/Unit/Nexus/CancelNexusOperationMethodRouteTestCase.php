<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Nexus;

use Temporal\Nexus\Handler\MethodCanceller;
use React\Promise\Deferred;
use Temporal\Internal\Nexus\NexusInvocationRegistry;
use Temporal\Internal\Transport\Router\CancelNexusOperationMethod;
use PHPUnit\Framework\Attributes\CoversClass;
use Temporal\Tests\Unit\AbstractUnit;
use Temporal\Worker\Environment\Environment;
use Temporal\Worker\Environment\EnvironmentInterface;
use Temporal\Worker\Transport\Command\Server\ServerRequest;
use Temporal\Worker\Transport\Command\Server\TickInfo;

#[CoversClass(CancelNexusOperationMethod::class)]
final class CancelNexusOperationMethodRouteTestCase extends AbstractUnit
{
    use AwaitsNexusPromise;

    private EnvironmentInterface $env;

    protected function setUp(): void
    {
        parent::setUp();
        $this->env = new Environment();
    }

    public function testRouteName(): void
    {
        $route = new CancelNexusOperationMethod(new NexusInvocationRegistry());

        self::assertSame('CancelNexusOperationMethod', $route->getName());
    }

    public function testCancelsRegisteredInvocationWithReason(): void
    {
        $registry = new NexusInvocationRegistry();
        $canceller = new MethodCanceller($this->env);
        $registry->register(42, $canceller);

        $route = new CancelNexusOperationMethod($registry);
        $request = $this->makeRequest(['invocationId' => 42, 'reason' => 'deadline']);

        $deferred = new Deferred();
        $route->handle($request, [], $deferred);

        $this->awaitCancelResult($deferred);
        self::assertTrue($canceller->isCancelled());
        self::assertSame('deadline', $canceller->getReason());
    }

    public function testUnknownInvocationIdIsNoOp(): void
    {
        $registry = new NexusInvocationRegistry();
        $route = new CancelNexusOperationMethod($registry);
        $request = $this->makeRequest(['invocationId' => 999, 'reason' => 'x']);

        $deferred = new Deferred();
        $route->handle($request, [], $deferred);

        $this->awaitCancelResult($deferred);
    }

    public function testZeroInvocationIdSkipsLookup(): void
    {
        $registry = new NexusInvocationRegistry();
        $canceller = new MethodCanceller($this->env);
        $registry->register(0, $canceller);

        $route = new CancelNexusOperationMethod($registry);
        $request = $this->makeRequest(['invocationId' => 0, 'reason' => 'x']);

        $deferred = new Deferred();
        $route->handle($request, [], $deferred);

        $this->awaitCancelResult($deferred);
        self::assertFalse($canceller->isCancelled());
    }

    public function testMissingReasonDefaultsToEmptyString(): void
    {
        $registry = new NexusInvocationRegistry();
        $canceller = new MethodCanceller($this->env);
        $registry->register(5, $canceller);

        $route = new CancelNexusOperationMethod($registry);
        $request = $this->makeRequest(['invocationId' => 5]);

        $deferred = new Deferred();
        $route->handle($request, [], $deferred);

        $this->awaitCancelResult($deferred);
        self::assertSame('', $canceller->getReason());
    }

    private function makeRequest(array $options): ServerRequest
    {
        return new ServerRequest(
            name: 'CancelNexusOperationMethod',
            info: new TickInfo(new \DateTimeImmutable()),
            options: $options,
        );
    }
}
