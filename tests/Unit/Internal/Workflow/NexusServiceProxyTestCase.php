<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Workflow;

use PHPUnit\Framework\Attributes\CoversClass;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use React\Promise\PromiseInterface;
use Temporal\DataConverter\Type;
use Temporal\Interceptor\Trait\WorkflowOutboundCallsInterceptorTrait;
use Temporal\Interceptor\WorkflowOutboundCalls\ExecuteNexusOperationInput;
use Temporal\Interceptor\WorkflowOutboundCallsInterceptor;
use Temporal\Internal\Declaration\Prototype\NexusOperationPrototype;
use Temporal\Internal\Declaration\Prototype\NexusServicePrototype;
use Temporal\Internal\Interceptor\Pipeline;
use Temporal\Internal\Workflow\NexusOperationStub;
use Temporal\Internal\Workflow\NexusServiceProxy;
use Temporal\Internal\Workflow\WorkflowContext;
use Temporal\Workflow\NexusOperationOptions;

use function React\Promise\resolve;

#[CoversClass(NexusServiceProxy::class)]
final class NexusServiceProxyTestCase extends TestCase
{
    public static function rewrites(): iterable
    {
        yield 'no interceptor' => [null, 'orig-ep', 'OrderService'];
        yield 'endpoint rewrite' => [['endpoint' => 'rewritten-ep'], 'rewritten-ep', 'OrderService'];
        yield 'service rewrite' => [['service' => 'RewrittenService'], 'orig-ep', 'RewrittenService'];
    }

    /**
     * @param array<string, string>|null $rewrite
     */
    #[DataProvider('rewrites')]
    public function testInterceptorRewritesOutgoingOptions(?array $rewrite, string $endpoint, string $service): void
    {
        $captured = null;
        $interceptors = [];
        if ($rewrite !== null) {
            $interceptors[] = new class($rewrite) implements WorkflowOutboundCallsInterceptor {
                use WorkflowOutboundCallsInterceptorTrait;

                public function __construct(
                    private readonly array $rewrite,
                ) {}

                public function executeNexusOperation(
                    ExecuteNexusOperationInput $input,
                    callable $next,
                ): PromiseInterface {
                    return $next($input->with(...$this->rewrite));
                }
            };
        }
        $proxy = $this->makeProxy($this->makeContext($captured), ...$interceptors);

        $proxy->placeOrder('order-1');

        self::assertInstanceOf(NexusOperationOptions::class, $captured);
        self::assertSame($endpoint, $captured->endpoint);
        self::assertSame($service, $captured->service);
    }

    public function testUnknownMethodThrowsBadMethodCall(): void
    {
        $captured = null;
        $proxy = $this->makeProxy($this->makeContext($captured));

        $this->expectException(\BadMethodCallException::class);
        $this->expectExceptionMessage(
            'Nexus service "' . NexusProxyTestService::class . '" has no operation method "unknownMethod". '
            . 'Did you forget the #[Operation] attribute on the method?',
        );

        $proxy->unknownMethod();
    }

    private function makeProxy(
        WorkflowContext $ctx,
        WorkflowOutboundCallsInterceptor ...$interceptors,
    ): NexusServiceProxy {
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
            Pipeline::prepare($interceptors),
        );
    }

    private function makeContext(?NexusOperationOptions &$captured): WorkflowContext
    {
        $ctx = $this->createMock(WorkflowContext::class);
        $ctx->method('newUntypedNexusOperationStub')
            ->willReturnCallback(static function (NexusOperationOptions $options) use (&$captured) {
                $captured = $options;

                return new class($options) extends NexusOperationStub {
                    public function __construct(
                        private readonly NexusOperationOptions $capturedOptions,
                    ) {}

                    public function getOptions(): NexusOperationOptions
                    {
                        return $this->capturedOptions;
                    }

                    public function execute(
                        string $operation,
                        array $args = [],
                        Type|string|\ReflectionClass|\ReflectionType|null $returnType = null,
                        array $nexusHeaders = [],
                    ): PromiseInterface {
                        return resolve(null);
                    }

                    public function start(
                        string $operation,
                        array $args = [],
                        Type|string|\ReflectionClass|\ReflectionType|null $returnType = null,
                        array $nexusHeaders = [],
                    ): PromiseInterface {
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
