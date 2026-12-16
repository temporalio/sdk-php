<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Tests\Nexus\Unit\Handler;

use Temporal\DataConverter\EncodedValues;
use Temporal\Nexus\Attribute\Operation;
use Temporal\Nexus\Attribute\Service;
use Temporal\Nexus\Exception\ErrorType;
use Temporal\Nexus\Exception\HandlerException;
use Temporal\Nexus\Handler\Internal\ServiceDispatcher;
use Temporal\Nexus\Handler\OperationCancelDetails;
use Temporal\Nexus\Handler\OperationContext;
use Temporal\Nexus\Handler\OperationStartDetails;
use Temporal\Nexus\Internal\WorkflowRunOperationToken;
use Temporal\Nexus\NexusOperationContext;
use Temporal\Tests\Nexus\Fixtures\Service\GreetingService;
use Temporal\Tests\Nexus\Fixtures\ServiceHandler\VoidService;
use Temporal\Tests\Nexus\Support\BindNexusService;
use Temporal\Tests\Nexus\Support\EncodesValues;
use Temporal\Tests\Nexus\Support\ExceptionAssertions;
use Temporal\Tests\Nexus\Support\MocksAsyncWorkflowClient;
use Temporal\Worker\Environment\Environment;
use Temporal\Worker\Environment\EnvironmentInterface;
use PHPUnit\Framework\Attributes\CoversClass;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

#[CoversClass(ServiceDispatcher::class)]
final class ServiceDispatcherTest extends TestCase
{
    use BindNexusService;
    use EncodesValues;
    use ExceptionAssertions;
    use MocksAsyncWorkflowClient;

    private const NS = 'sample-ns';
    private const TQ = 'sample-tq';

    private EnvironmentInterface $env;

    protected function setUp(): void
    {
        parent::setUp();
        $this->env = new Environment();
    }

    public function testSyncHandlerReturnsSyncResult(): void
    {
        $result = self::newGreetingHandler()->startOperation(
            $this->newGreetingContext('sayHello1'),
            new OperationStartDetails(requestId: 'r1'),
            self::encode('SomeUser'),
            null,
            new NexusOperationContext(),
        );

        self::assertSame('Hello, SomeUser!', $result->value->getValue(0, 'string'));
    }

    public function testAsyncHandlerReturnsToken(): void
    {
        $result = self::newGreetingHandler()->startOperation(
            $this->newGreetingContext('sayHello2'),
            new OperationStartDetails(requestId: 'r3'),
            self::encode('SomeUser'),
            $this->asyncClient(),
            $this->asyncOperationContext(),
        );

        $expectedToken = WorkflowRunOperationToken::generate(self::NS, GreetingService::WORKFLOW_ID);
        self::assertSame($expectedToken, $result->info->token);
    }

    public function testAsyncHandlerWithoutWorkflowClientSurfacesLogicException(): void
    {
        $handler = self::newGreetingHandler();

        $e = self::assertThrown(\LogicException::class, fn() => $handler->startOperation(
            $this->newGreetingContext('sayHello2'),
            new OperationStartDetails(requestId: 'r3'),
            self::encode('SomeUser'),
            null,
            $this->asyncOperationContext(),
        ));

        self::assertSame(
            'Nexus::getWorkflowClient() requires a WorkflowClient. Async Nexus operations'
            . ' need cluster access; provide a WorkflowClient to the WorkerFactory.',
            $e->getMessage(),
        );
    }

    public function testAsyncHandlerCollectsLinksOnLinkSuffixedInput(): void
    {
        $context = $this->newGreetingContext('sayHello2');

        self::newGreetingHandler()->startOperation(
            $context,
            new OperationStartDetails(requestId: 'r4'),
            self::encode('SomeUser-link'),
            $this->asyncClient(),
            $this->asyncOperationContext(),
        );

        $links = $context->links->all();
        self::assertCount(2, $links);
        self::assertSame('http://somepath?k=v', $links[0]->uri);
        self::assertSame('com.example.MyResource', $links[0]->type);
        self::assertSame(
            'temporal:///namespaces/sample-ns/workflows/greeting-workflow/run-1/history'
            . '?referenceType=EventReference&eventType=WorkflowExecutionStarted',
            $links[1]->uri,
        );
        self::assertSame('temporal.api.common.v1.Link.WorkflowEvent', $links[1]->type);
    }

    /**
     * @return iterable<string, array{string, string, string}>
     */
    public static function unknownTargetProvider(): iterable
    {
        yield 'unknown service' => ['NonExistent', 'op', "Unrecognized service 'NonExistent'"];
        yield 'unknown operation' => [
            'VoidServiceInterface',
            'nonExistent',
            "Service 'VoidServiceInterface' has no operation 'nonExistent'",
        ];
    }

    #[DataProvider('unknownTargetProvider')]
    public function testUnknownTargetIsNotFound(string $service, string $operation, string $message): void
    {
        $handler = self::newVoidHandler();

        $e = self::assertThrown(HandlerException::class, fn() => $handler->startOperation(
            new OperationContext(service: $service, operation: $operation, env: $this->env),
            new OperationStartDetails(requestId: 'r1'),
            EncodedValues::empty(),
            null,
            new NexusOperationContext(),
        ));

        self::assertSame(ErrorType::NotFound, $e->errorType);
        self::assertSame($message, $e->getMessage());
    }

    public function testCancelOnSyncHandlerThrowsNotImplemented(): void
    {
        $handler = self::newVoidHandler();

        $e = self::assertThrown(HandlerException::class, fn() => $handler->cancelOperation(
            new OperationContext(service: 'VoidServiceInterface', operation: 'operation', env: $this->env),
            new OperationCancelDetails(operationToken: 'some-token'),
            null,
            new NexusOperationContext(),
        ));

        self::assertSame(ErrorType::NotImplemented, $e->errorType);
        self::assertSame('Operation VoidServiceInterface/operation is synchronous and cannot be cancelled', $e->getMessage());
    }

    private static function newGreetingHandler(): ServiceDispatcher
    {
        return ServiceDispatcher::create(
            dataConverter: self::dataConverter(),
            instances: [self::bindNexusService(new GreetingService(static fn(string $name): string => "greeting-{$name}"))],
        );
    }

    private static function newVoidHandler(): ServiceDispatcher
    {
        return ServiceDispatcher::create(
            dataConverter: self::dataConverter(),
            instances: [self::bindNexusService(new VoidService())],
        );
    }

    private function newGreetingContext(string $operation): OperationContext
    {
        return new OperationContext(service: 'GreetingServiceInterface', operation: $operation, env: $this->env);
    }

    private function asyncOperationContext(): NexusOperationContext
    {
        return new NexusOperationContext(self::NS, self::TQ);
    }
}
