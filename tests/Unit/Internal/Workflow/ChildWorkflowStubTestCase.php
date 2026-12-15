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
use Temporal\Exception\Failure\ApplicationFailure;
use Temporal\Internal\Interceptor\Pipeline;
use Temporal\Internal\Marshaller\Mapper\AttributeMapperFactory;
use Temporal\Internal\Marshaller\Marshaller;
use Temporal\Internal\Transport\Request\GetChildWorkflowExecution;
use Temporal\Internal\Workflow\ChildWorkflowStub;
use Temporal\Worker\Transport\Command\RequestInterface;
use Temporal\Workflow;
use Temporal\Workflow\ChildWorkflowOptions;
use Temporal\Workflow\WorkflowContextInterface;
use Temporal\Workflow\WorkflowExecution;

final class ChildWorkflowStubTestCase extends TestCase
{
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

    protected function tearDown(): void
    {
        Workflow::setCurrentContext(null);
        parent::tearDown();
    }

    #[Test]
    #[DataProvider('startupResults')]
    public function executionObserverRunsBeforeStartConsumer(\Closure $settle, array $expectedOrder): void
    {
        $startup = new Deferred();
        $stub = $this->createChildStub($startup);
        $order = [];
        $start = $stub->start();
        $stub->getExecution()->then(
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
}
