<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Workflow\Process;

use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Tests\Unit\AbstractUnit;
use Temporal\Tests\Unit\Framework\WorkerFactoryMock;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowMethod;

use function React\Promise\set_rejection_handler;

final class ScopeAwaitCompletableResultTestCase extends AbstractUnit
{
    private array $unhandled = [];

    public function testThenRegisteredBeforeTheAwaitersRunsFirst(): void
    {
        $this->assertWorkflowReturns('then, child, root', new
        #[Workflow\WorkflowInterface]
        class {
            #[WorkflowMethod(name: 'AwaitTimer')]
            public function handler(): iterable
            {
                $log = [];
                $timer = Workflow::timer(1);
                $timer->then(static function () use (&$log): void {
                    $log[] = 'then';
                });
                $child = Workflow::async(static function () use ($timer, &$log): iterable {
                    yield $timer;
                    $log[] = 'child';
                });
                yield $timer;
                $log[] = 'root';
                yield $child;

                return \implode(', ', $log);
            }
        });
    }

    public function testThenRegisteredAfterAnAwaiterRunsAfterIt(): void
    {
        $this->assertWorkflowReturns('child, then, root', new
        #[Workflow\WorkflowInterface]
        class {
            #[WorkflowMethod(name: 'AwaitTimer')]
            public function handler(): iterable
            {
                $log = [];
                $timer = Workflow::timer(1);
                $child = Workflow::async(static function () use ($timer, &$log): iterable {
                    yield $timer;
                    $log[] = 'child';
                });
                $timer->then(static function () use (&$log): void {
                    $log[] = 'then';
                });
                yield $timer;
                $log[] = 'root';
                yield $child;

                return \implode(', ', $log);
            }
        });
    }

    public function testFailureOfAnotherScopeDuringResumeDoesNotAbortTheBatch(): void
    {
        $factory = WorkerFactoryMock::create();
        $worker = $factory->newWorker();
        $worker->registerWorkflowObject(new
        #[Workflow\WorkflowInterface]
        class {
            #[WorkflowMethod(name: 'AwaitTimer')]
            public function handler(): iterable
            {
                $armed = false;
                Workflow::async(static function () use (&$armed): iterable {
                    yield Workflow::await(static function () use (&$armed): bool {
                        if ($armed) {
                            throw new \RuntimeException('condition failed');
                        }

                        return false;
                    });
                });
                yield Workflow::timer(1);
                $armed = true;
                yield Workflow::timer(1);
            }
        });
        $worker->runWorkflow('AwaitTimer');
        $worker->expectTimer(1);
        $worker->expectTimer(1);
        $factory->run($worker);
        $this->addToAssertionCount(1);
    }

    public function testRejectedAwaitLeavesNoUnhandledRejection(): void
    {
        $this->assertWorkflowReturns('cancelled', new
        #[Workflow\WorkflowInterface]
        class {
            #[WorkflowMethod(name: 'AwaitTimer')]
            public function handler(): iterable
            {
                $log = [];
                $scope = Workflow::async(static function () use (&$log): iterable {
                    try {
                        yield Workflow::await(static fn(): bool => false);
                    } catch (CanceledFailure) {
                        $log[] = 'cancelled';
                    }
                });
                $timer = Workflow::timer(1);
                $timer->then(static fn() => $scope->cancel());
                yield $timer;
                yield Workflow::timer(1);

                return \implode(', ', $log);
            }
        }, 2);
        \gc_collect_cycles();

        $this->assertSame([], $this->unhandled);
    }

    protected function setUp(): void
    {
        parent::setUp();
        set_rejection_handler(function (\Throwable $e): void {
            $this->unhandled[] = $e::class;
        });
    }

    protected function tearDown(): void
    {
        set_rejection_handler(null);
        parent::tearDown();
    }

    private function assertWorkflowReturns(string $result, object $workflow, int $timers = 1): void
    {
        $factory = WorkerFactoryMock::create();
        $worker = $factory->newWorker();
        $worker->registerWorkflowObject($workflow);
        $worker->runWorkflow('AwaitTimer');
        for ($i = 0; $i < $timers; ++$i) {
            $worker->expectTimer(1);
        }
        $worker->assertWorkflowReturns($result);
        $factory->run($worker);
        $this->addToAssertionCount(1);
    }
}
