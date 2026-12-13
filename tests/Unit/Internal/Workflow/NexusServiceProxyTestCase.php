<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Workflow;

use PHPUnit\Framework\Attributes\CoversClass;
use PHPUnit\Framework\TestCase;
use React\Promise\PromiseInterface;
use Temporal\DataConverter\Type;
use Temporal\Internal\Declaration\Prototype\NexusOperationPrototype;
use Temporal\Internal\Declaration\Prototype\NexusServicePrototype;
use Temporal\Internal\Workflow\NexusOperationStub;
use Temporal\Internal\Workflow\NexusServiceProxy;
use Temporal\Internal\Workflow\WorkflowContext;
use Temporal\Workflow\NexusOperationOptions;

use function React\Promise\resolve;

#[CoversClass(NexusServiceProxy::class)]
final class NexusServiceProxyTestCase extends TestCase
{
    public function testCallExecutesTheOperationOnTheStub(): void
    {
        $calls = [];
        $proxy = $this->makeProxy($this->makeContext($calls));

        $proxy->placeOrder('order-1');

        self::assertCount(1, $calls);
        [$options, $operation, $args, $returnType] = $calls[0];
        self::assertSame('orig-ep', $options->endpoint);
        self::assertSame('OrderService', $options->service);
        self::assertSame('place-order', $operation);
        self::assertSame(['order-1'], $args);
        self::assertEquals(Type::create(Type::TYPE_STRING), $returnType);
    }

    public function testUnknownMethodThrowsBadMethodCall(): void
    {
        $calls = [];
        $proxy = $this->makeProxy($this->makeContext($calls));

        $this->expectException(\BadMethodCallException::class);
        $this->expectExceptionMessage(
            'Nexus service "' . NexusProxyTestService::class . '" has no operation method "unknownMethod". '
            . 'Did you forget the #[Operation] attribute on the method?',
        );

        $proxy->unknownMethod();
    }

    private function makeProxy(WorkflowContext $ctx): NexusServiceProxy
    {
        $reflection = new \ReflectionClass(NexusProxyTestService::class);
        $operation = new NexusOperationPrototype(
            name: 'place-order',
            methodName: 'placeOrder',
            inputType: Type::create(Type::TYPE_STRING),
            outputType: Type::create(Type::TYPE_STRING),
            async: false,
            handler: $reflection->getMethod('placeOrder'),
        );

        return new NexusServiceProxy(
            NexusProxyTestService::class,
            new NexusServicePrototype('OrderService', ['place-order' => $operation], $reflection),
            NexusOperationOptions::new()->withEndpoint('orig-ep')->withService('OrderService'),
            $ctx,
        );
    }

    /**
     * @param list<array{NexusOperationOptions, string, array, mixed}> $calls
     */
    private function makeContext(array &$calls): WorkflowContext
    {
        $ctx = $this->createMock(WorkflowContext::class);
        $ctx->method('newUntypedNexusOperationStub')
            ->willReturnCallback(static function (NexusOperationOptions $options) use (&$calls) {
                return new class($options, $calls) extends NexusOperationStub {
                    public function __construct(
                        private readonly NexusOperationOptions $capturedOptions,
                        private array &$calls,
                    ) {}

                    public function execute(
                        string $operation,
                        array $args = [],
                        Type|string|\ReflectionClass|\ReflectionType|null $returnType = null,
                        array $nexusHeaders = [],
                    ): PromiseInterface {
                        $this->calls[] = [$this->capturedOptions, $operation, $args, $returnType];
                        return resolve(null);
                    }
                };
            });

        return $ctx;
    }
}

interface NexusProxyTestService
{
    public function placeOrder(string $order): string;
}
