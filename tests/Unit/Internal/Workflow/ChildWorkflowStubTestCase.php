<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Workflow;

use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\Attributes\Test;
use PHPUnit\Framework\TestCase;
use React\Promise\Deferred;
use React\Promise\PromiseInterface;
use Spiral\Attributes\AttributeReader;
use Temporal\DataConverter\EncodedValues;
use Temporal\DataConverter\ValuesInterface;
use Temporal\Exception\Failure\ApplicationFailure;
use Temporal\Interceptor\Header;
use Temporal\Internal\Interceptor\Pipeline;
use Temporal\Internal\Marshaller\Mapper\AttributeMapperFactory;
use Temporal\Internal\Marshaller\Marshaller;
use Temporal\Internal\Marshaller\MarshallerInterface;
use Temporal\Internal\Transport\Request\GetChildWorkflowExecution;
use Temporal\Internal\Workflow\ChildWorkflowStub;
use Temporal\Promise;
use Temporal\Worker\Transport\Command\RequestInterface;
use Temporal\Workflow;
use Temporal\Workflow\ChildWorkflowOptions;
use Temporal\Workflow\WorkflowContextInterface;
use Temporal\Workflow\WorkflowExecution;

final class ChildWorkflowStubTestCase extends TestCase
{
    public static function preStartCalls(): array
    {
        return [
            'get result' => ['getResult', []],
            'get result async' => ['getResultAsync', []],
        ];
    }

    public static function startupResults(): iterable
    {
        yield 'started' => [
            static fn(Deferred $startup) => $startup->resolve(
                EncodedValues::fromValues([new WorkflowExecution('child', 'run')]),
            ),
            ['execution fulfilled', 'start fulfilled'],
        ];
        yield 'failed' => [
            static fn(Deferred $startup) => $startup->reject(
                new ApplicationFailure(
                    'child workflow execution already started',
                    'ChildWorkflowExecutionAlreadyStartedError',
                    false,
                ),
            ),
            ['execution rejected', 'start rejected'],
        ];
    }

    #[DataProvider('preStartCalls')]
    public function testOperationsThatRequireAStartedChildFailImmediately(string $method, array $args): void
    {
        try {
            $this->stub()->{$method}(...$args);
            self::fail('Expected a call before start to fail.');
        } catch (\TypeError $error) {
            self::assertSame(\TypeError::class, $error::class);
            self::assertSame('Child workflow has not been started', $error->getMessage());
        }
    }

    public function testExecutionRequestedBeforeStartResolvesAfterTheStart(): void
    {
        $startup = new Deferred();
        $stub = $this->createChildStub($startup);
        $execution = null;

        $stub->getExecutionAsync()->then(static function (WorkflowExecution $value) use (&$execution): void {
            $execution = $value;
        });
        $stub->startAsync();
        $startup->resolve(EncodedValues::fromValues([new WorkflowExecution('child', 'run')]));

        self::assertInstanceOf(WorkflowExecution::class, $execution);
        self::assertSame('run', $execution->getRunID());
    }

    public function testSignalQueuedBeforeStartIsSentAfterTheStart(): void
    {
        $startup = new Deferred();
        $requests = [];
        $context = $this->createStub(WorkflowContextInterface::class);
        $context->method('request')->willReturnCallback(
            static function (RequestInterface $request) use ($startup, &$requests): PromiseInterface {
                $requests[] = $request->getName();

                return $request instanceof GetChildWorkflowExecution
                    ? $startup->promise()
                    : (new Deferred())->promise();
            },
        );
        Workflow::setCurrentContext($context);
        $stub = $this->stub();

        $stub->signalAsync('notify');
        $stub->startAsync();
        $startup->resolve(EncodedValues::fromValues([new WorkflowExecution('child', 'run')]));

        self::assertSame(['ExecuteChildWorkflow', 'GetChildWorkflowExecution', 'SignalExternalWorkflow'], $requests);
    }

    public function testStartFailureRejectsExecutionAndDependentOperations(): void
    {
        $error = new \RuntimeException('child start failed');
        $context = $this->createStub(WorkflowContextInterface::class);
        $context->method('request')->willReturn(Promise::reject($error));
        Workflow::setCurrentContext($context);

        $stub = $this->stub();
        $this->assertRejectedWith($stub->startAsync(), $error);
        $this->assertRejectedWith($stub->getExecutionAsync(), $error);
        $this->assertRejectedWith($stub->getResultAsync(), $error);
        $this->assertRejectedWith($stub->signalAsync('notify'), $error);
    }

    public function testAStartResponseWithoutAnExecutionRejectsTheExecutionObservers(): void
    {
        $startup = new Deferred();
        $stub = $this->createChildStub($startup);
        $execution = 'pending';
        $stub->getExecutionAsync()->then(null, static function (\Throwable $error) use (&$execution): void {
            $execution = $error::class;
        });
        $start = 'pending';
        $stub->startAsync()->then(null, static function (\Throwable $error) use (&$start): void {
            $start = $error::class;
        });

        $startup->resolve(EncodedValues::fromValues([null]));

        self::assertSame(\TypeError::class, $execution);
        self::assertSame(\TypeError::class, $start);
    }

    public function testSynchronousStartFailureLeavesAConsistentlyFailedStub(): void
    {
        $error = new \RuntimeException('request setup failed');
        $context = $this->createStub(WorkflowContextInterface::class);
        $context->method('request')->willThrowException($error);
        Workflow::setCurrentContext($context);

        $stub = $this->stub();

        try {
            $stub->startAsync();
            self::fail('Expected child start setup to fail.');
        } catch (\RuntimeException $actual) {
            self::assertSame($error, $actual);
        }

        $this->assertRejectedWith($stub->getExecutionAsync(), $error);
        $this->assertRejectedWith($stub->getResultAsync(), $error);
        $this->assertRejectedWith($stub->signalAsync('notify'), $error);
    }

    public function testExecutionDecodeFailureRejectsAllDependentOperations(): void
    {
        $error = new \RuntimeException('execution payload is invalid');
        $values = $this->createStub(ValuesInterface::class);
        $values->method('getValue')->willThrowException($error);

        $context = $this->createStub(WorkflowContextInterface::class);
        $context->method('request')->willReturnOnConsecutiveCalls(
            Promise::resolve(EncodedValues::empty()),
            Promise::resolve($values),
        );
        Workflow::setCurrentContext($context);

        $stub = $this->stub();
        $this->assertRejectedWith($stub->startAsync(), $error);
        $this->assertRejectedWith($stub->getExecutionAsync(), $error);
        $this->assertRejectedWith($stub->getResultAsync(), $error);
        $this->assertRejectedWith($stub->signalAsync('notify'), $error);
    }

    #[Test]
    #[DataProvider('startupResults')]
    public function executionObserverRunsBeforeStartConsumer(\Closure $settle, array $expectedOrder): void
    {
        $startup = new Deferred();
        $stub = $this->createChildStub($startup);
        $order = [];
        $start = $stub->startAsync();
        $stub->getExecutionAsync()->then(
            static function () use (&$order): void {
                $order[] = 'execution fulfilled';
            },
            static function () use (&$order): void {
                $order[] = 'execution rejected';
            },
        );
        $start->then(
            static function () use (&$order): void {
                $order[] = 'start fulfilled';
            },
            static function () use (&$order): void {
                $order[] = 'start rejected';
            },
        );

        $settle($startup);

        self::assertSame($expectedOrder, $order);
    }

    protected function tearDown(): void
    {
        Workflow::setCurrentContext(null);
        parent::tearDown();
    }

    private function stub(): ChildWorkflowStub
    {
        $marshaller = $this->createStub(MarshallerInterface::class);
        $marshaller->method('marshal')->willReturn([]);

        return new ChildWorkflowStub(
            $marshaller,
            'TestChildWorkflow',
            ChildWorkflowOptions::new()->withWorkflowId('child-id')->withNamespace('default'),
            Header::empty(),
            Pipeline::prepare([]),
        );
    }

    private function createChildStub(Deferred $startup): ChildWorkflowStub
    {
        $context = $this->createMock(WorkflowContextInterface::class);
        $context->method('request')->willReturnCallback(
            static fn(RequestInterface $request): PromiseInterface => $request instanceof GetChildWorkflowExecution
                ? $startup->promise()
                : (new Deferred())->promise(),
        );
        Workflow::setCurrentContext($context);

        return new ChildWorkflowStub(
            new Marshaller(new AttributeMapperFactory(new AttributeReader())),
            'ChildWorkflow',
            ChildWorkflowOptions::new()->withWorkflowId('child')->withNamespace('default'),
            [],
            Pipeline::prepare([]),
        );
    }

    private function assertRejectedWith(PromiseInterface $promise, \Throwable $expected): void
    {
        $actual = null;
        $promise->then(
            static fn() => self::fail('Expected the promise to reject.'),
            static function (\Throwable $error) use (&$actual): void {
                $actual = $error;
            },
        );

        self::assertSame($expected, $actual);
    }
}
