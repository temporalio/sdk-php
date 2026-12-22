<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Workflow\Process;

use Internal\Destroy\Destroyable;
use PHPUnit\Framework\TestCase;
use Temporal\DataConverter\DataConverter;
use Temporal\DataConverter\EncodedValues;
use Temporal\DataConverter\ValuesInterface;
use Temporal\Exception\ExceptionInterceptor;
use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Interceptor\SimplePipelineProvider;
use Temporal\Internal\Declaration\Prototype\WorkflowPrototype;
use Temporal\Internal\Declaration\WorkflowInstance\QueryDispatcher;
use Temporal\Internal\Declaration\WorkflowInstance\SignalDispatcher;
use Temporal\Internal\Declaration\WorkflowInstance\UpdateDispatcher;
use Temporal\Internal\Declaration\WorkflowInstanceInterface;
use Temporal\Internal\ServiceContainer;
use Temporal\Internal\Workflow\Input;
use Temporal\Internal\Workflow\Process\Scope;
use Temporal\Internal\Workflow\WorkflowContext;
use Temporal\Tests\Unit\Framework\WorkerFactoryMock;
use Temporal\Worker\Logger\StderrLogger;
use Temporal\Worker\Transport\Command\Server\SuccessResponse;
use Temporal\Worker\Transport\Command\Server\TickInfo;
use Temporal\Workflow;
use Temporal\Workflow\ChildWorkflowOptions;
use Temporal\Workflow\ChildWorkflowCancellationType;

final class ChildWorkflowStubCancellationTestCase extends TestCase
{
    private WorkerFactoryMock $factory;
    private ChildCancellationRootScope $root;

    public function testBlockingChildStubExecuteWaitsForTheChildOutcomeOnCancel(): void
    {
        $this->executeChildAndCancel(ChildWorkflowCancellationType::WaitCancellationCompleted);
    }

    public function testBlockingChildStubExecuteWaitsForTheChildOutcomeOnTryCancel(): void
    {
        $this->executeChildAndCancel(ChildWorkflowCancellationType::TryCancel);
    }

    private function executeChildAndCancel(ChildWorkflowCancellationType $type): void
    {
        $observed = null;

        $this->startRoot(static function () use (&$observed, $type): void {
            $observed = Workflow::newUntypedChildWorkflowStub(
                'ChildWorkflow',
                ChildWorkflowOptions::new()->withChildWorkflowCancellationType($type),
            )->execute();
        });
        $this->flush();

        $names = [];
        $ids = [];
        foreach ($this->factory->getQueue() as $command) {
            $names[] = $command->getName();
            $ids[] = $command->getID();
        }
        self::assertSame(['ExecuteChildWorkflow', 'GetChildWorkflowExecution'], $names);
        [$childId, $executionId] = $ids;

        $this->root->cancel(new CanceledFailure('operator asked'));
        $this->flush();

        $cancels = [];
        foreach ($this->factory->getQueue() as $command) {
            $cancels[] = [$command->getName(), $command->getOptions()];
        }
        self::assertSame([
            ['Cancel', ['ids' => [$childId]]],
            ['Cancel', ['ids' => [$executionId]]],
        ], $cancels);
        self::assertNull($observed);

        $client = $this->factory->getClient();
        $tick = new TickInfo(new \DateTimeImmutable());
        $client->dispatch(new SuccessResponse(
            EncodedValues::fromValues([new Workflow\WorkflowExecution('child', 'run')]),
            $executionId,
            $tick,
        ));
        $this->flush();
        self::assertNull($observed);

        $client->dispatch(new SuccessResponse(
            EncodedValues::fromValues(['child result']),
            $childId,
            $tick,
        ));
        $this->flush();
        self::assertSame('child result', $observed);
    }

    protected function setUp(): void
    {
        $this->factory = new WorkerFactoryMock(DataConverter::createDefault());
        $services = ServiceContainer::fromWorkerFactory(
            $this->factory,
            ExceptionInterceptor::createDefault(),
            new SimplePipelineProvider(),
            new StderrLogger(),
        );

        $workflow = new \stdClass();
        $prototype = new WorkflowPrototype('fiber-child-cancel-gap', null, new \ReflectionClass($workflow));
        $instance = $this->createMockForIntersectionOfInterfaces([
            WorkflowInstanceInterface::class,
            Destroyable::class,
        ]);
        $instance->method('getQueryDispatcher')->willReturn(new QueryDispatcher($prototype, $workflow));
        $instance->method('getSignalDispatcher')->willReturn(new SignalDispatcher($prototype, $workflow));
        $instance->method('getUpdateDispatcher')->willReturn(new UpdateDispatcher($prototype, $workflow));

        $context = new WorkflowContext(
            $services,
            $services->client,
            $instance,
            new Input(),
            EncodedValues::empty(),
        );
        $context->setReadonly(false);
        $this->root = new ChildCancellationRootScope($services);
        $this->root->bind($context);
    }

    protected function tearDown(): void
    {
        Workflow::setCurrentContext(null);
    }

    private function startRoot(callable $handler): void
    {
        $this->root->start(
            static fn(ValuesInterface $values): mixed => $handler(),
            EncodedValues::empty(),
            false,
        );
    }

    private function flush(): void
    {
        for ($i = 0; $i < 8; ++$i) {
            $this->factory->tick();
        }
    }
}

final class ChildCancellationRootScope extends Scope
{
    public function bind(WorkflowContext $context): void
    {
        $this->setContext($context);
    }
}
