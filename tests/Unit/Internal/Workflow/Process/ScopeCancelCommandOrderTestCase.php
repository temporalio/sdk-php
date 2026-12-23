<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Workflow\Process;

use Internal\Destroy\Destroyable;
use PHPUnit\Framework\TestCase;
use Temporal\Activity\ActivityOptions;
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
use Temporal\Workflow;

final class ScopeCancelCommandOrderTestCase extends TestCase
{
    private WorkerFactoryMock $factory;
    private CancelOrderRootScope $root;

    public function testPendingActivityCancelIsQueuedBeforeCommandsFromTheCatchBlock(): void
    {
        $this->startRoot(static function (): string {
            Workflow::newUntypedActivityStub(ActivityOptions::new()->withStartToCloseTimeout(5))
                ->executeAsync('PendingActivity');

            try {
                Workflow::await(static fn(): bool => false);
            } catch (CanceledFailure) {
                Workflow::asyncDetached(static fn() => Workflow::timer(7));
            }

            return 'done';
        });
        $this->flush();
        $this->sendQueuedCommands();

        $this->root->cancel(new CanceledFailure('operator asked'));
        $this->flush();

        self::assertSame(['Cancel', 'NewTimer'], $this->queuedCommandNames());
    }

    public function testChildScopeTimerCancelIsQueuedBeforeCommandsFromTheCatchBlock(): void
    {
        $this->startRoot(static function (): string {
            Workflow::async(static fn() => Workflow::timer(100));

            try {
                Workflow::await(static fn(): bool => false);
            } catch (CanceledFailure) {
                Workflow::asyncDetached(static fn() => Workflow::timer(7));
            }

            return 'done';
        });
        $this->flush();
        $this->sendQueuedCommands();

        $this->root->cancel(new CanceledFailure('operator asked'));
        $this->flush();

        self::assertSame(['Cancel', 'NewTimer'], $this->queuedCommandNames());
    }

    public function testActivityCancelAfterAChildScopeIsQueuedBeforeCommandsFromTheCatchBlock(): void
    {
        $this->startRoot(static function (): string {
            Workflow::async(static fn() => Workflow::await(static fn(): bool => false));
            Workflow::newUntypedActivityStub(ActivityOptions::new()->withStartToCloseTimeout(5))
                ->executeAsync('PendingActivity');

            try {
                Workflow::await(static fn(): bool => false);
            } catch (CanceledFailure) {
                Workflow::asyncDetached(static fn() => Workflow::timer(7));
            }

            return 'done';
        });
        $this->flush();
        $this->sendQueuedCommands();

        $this->root->cancel(new CanceledFailure('operator asked'));
        $this->flush();

        self::assertSame(['Cancel', 'NewTimer'], $this->queuedCommandNames());
    }

    public function testChildScopeTimerCancelIsQueuedBeforeTheWorkflowCompletes(): void
    {
        $queuedOnCompletion = null;

        $this->startRoot(static function (): string {
            Workflow::async(static fn() => Workflow::timer(100));

            try {
                Workflow::await(static fn(): bool => false);
            } catch (CanceledFailure) {
                return 'cancelled';
            }

            return 'done';
        });
        $this->root->then(function () use (&$queuedOnCompletion): void {
            $queuedOnCompletion = $this->queuedCommandNames();
        });
        $this->flush();
        $this->sendQueuedCommands();

        $this->root->cancel(new CanceledFailure('operator asked'));
        $this->flush();

        self::assertSame(['Cancel'], $queuedOnCompletion);
    }

    public function testCommandsAfterCancelAreQueuedBeforeCommandsFromTheCancelledScope(): void
    {
        $released = false;

        $this->startRoot(static function () use (&$released): string {
            $scope = Workflow::async(static function (): void {
                try {
                    Workflow::await(static fn(): bool => false);
                } catch (CanceledFailure) {
                    Workflow::asyncDetached(static fn() => Workflow::timer(7));
                }
            });

            Workflow::await(static function () use (&$released): bool {
                return $released;
            });
            $scope->cancel();
            Workflow::newUntypedActivityStub(ActivityOptions::new()->withStartToCloseTimeout(5))
                ->executeAsync('AfterCancel');
            Workflow::await(static fn(): bool => false);

            return 'done';
        });
        $this->flush();

        $released = true;
        $this->root->getContext()->resolveConditions();
        $this->flush();

        self::assertSame(['ExecuteActivity', 'NewTimer'], $this->queuedCommandNames());
    }

    public function testCancelledScopeWaitingForAllWaitsForItsChildScope(): void
    {
        $this->startRoot(static function (): string {
            try {
                Workflow::all([Workflow::async(static fn() => Workflow::timer(5))]);
            } catch (CanceledFailure) {
                Workflow::asyncDetached(static fn() => Workflow::timer(7));
            }

            return 'done';
        });
        $this->flush();
        $this->sendQueuedCommands();

        $this->root->cancel(new CanceledFailure('operator asked'));
        $this->flush();

        self::assertSame(['Cancel'], $this->queuedCommandNames());
    }

    public function testCancelHookStartsADetachedScopeWhenTheWorkflowIsCancelledFromOutside(): void
    {
        $this->startRoot(static function (): string {
            $child = Workflow::async(static fn() => Workflow::timer(1));
            $child->onCancel(static function (): void {
                Workflow::asyncDetached(static fn() => Workflow::timer(3));
            });
            Workflow::async(static fn() => Workflow::timer(2));
            Workflow::timer(10);

            return 'done';
        });
        $this->flush();
        $this->sendQueuedCommands();

        $this->root->cancel();
        $this->flush();

        self::assertSame(['Cancel', 'NewTimer', 'Cancel', 'Cancel'], $this->queuedCommandNames());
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
        $prototype = new WorkflowPrototype('fiber-cancel-order-gap', null, new \ReflectionClass($workflow));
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
        $this->root = new CancelOrderRootScope($services);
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

    private function sendQueuedCommands(): void
    {
        $queue = $this->factory->getQueue();
        $ids = [];
        foreach ($queue as $command) {
            $ids[] = $command->getID();
        }

        foreach ($ids as $id) {
            $queue->pull($id);
        }
    }

    /**
     * @return list<string>
     */
    private function queuedCommandNames(): array
    {
        $names = [];
        foreach ($this->factory->getQueue() as $command) {
            $names[] = $command->getName();
        }

        return $names;
    }

    private function flush(): void
    {
        for ($i = 0; $i < 8; ++$i) {
            $this->factory->tick();
        }
    }
}

final class CancelOrderRootScope extends Scope
{
    public function bind(WorkflowContext $context): void
    {
        $this->setContext($context);
    }
}
