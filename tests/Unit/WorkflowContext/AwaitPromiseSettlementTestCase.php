<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\WorkflowContext;

use Temporal\Tests\Unit\Framework\WorkerFactoryMock;
use Temporal\Tests\Unit\Framework\WorkerMock;
use Temporal\Tests\Unit\AbstractUnit;
use Temporal\Worker\WorkerFactoryInterface;
use Temporal\Worker\WorkerInterface;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowMethod;

use function React\Promise\reject;
use function React\Promise\resolve;

final class AwaitPromiseSettlementTestCase extends AbstractUnit
{
    private WorkerFactoryInterface $factory;
    /** @var WorkerMock|WorkerInterface */
    private $worker;

    protected function setUp(): void
    {
        $this->factory = WorkerFactoryMock::create();
        $this->worker = $this->factory->newWorker();

        parent::setUp();
    }

    public function testClosureFalseTimesOut(): void
    {
        $this->addToAssertionCount(1);
        $this->worker->registerWorkflowObject(
            new
            #[Workflow\WorkflowInterface]
            class {
                #[WorkflowMethod(name: 'AwaitPromiseWorkflow')]
                public function handler(): iterable
                {
                    $result = yield Workflow::awaitWithTimeout(5, static fn(): bool => false);

                    return $result === false ? 'TIMEOUT' : 'MET';
                }
            }
        );

        $this->worker->runWorkflow('AwaitPromiseWorkflow');
        $this->worker->assertWorkflowReturns('TIMEOUT');
        $this->factory->run($this->worker);
    }

    public function testClosureTrueUnblocks(): void
    {
        $this->addToAssertionCount(1);
        $this->worker->registerWorkflowObject(
            new
            #[Workflow\WorkflowInterface]
            class {
                #[WorkflowMethod(name: 'AwaitPromiseWorkflow')]
                public function handler(): iterable
                {
                    $result = yield Workflow::awaitWithTimeout(5, static fn(): bool => true);

                    return $result === true ? 'MET' : 'TIMEOUT';
                }
            }
        );

        $this->worker->runWorkflow('AwaitPromiseWorkflow');
        $this->worker->assertWorkflowReturns('MET');
        $this->factory->run($this->worker);
    }

    public function testFulfilledPromiseUnblocks(): void
    {
        $this->addToAssertionCount(1);
        $this->worker->registerWorkflowObject(
            new
            #[Workflow\WorkflowInterface]
            class {
                #[WorkflowMethod(name: 'AwaitPromiseWorkflow')]
                public function handler(): iterable
                {
                    $result = yield Workflow::awaitWithTimeout(5, resolve(true));

                    return $result === true ? 'MET' : 'TIMEOUT';
                }
            }
        );

        $this->worker->runWorkflow('AwaitPromiseWorkflow');
        $this->worker->assertWorkflowReturns('MET');
        $this->factory->run($this->worker);
    }

    public function testSingleRejectedPromisePropagates(): void
    {
        $this->addToAssertionCount(1);
        $this->worker->registerWorkflowObject(
            new
            #[Workflow\WorkflowInterface]
            class {
                #[WorkflowMethod(name: 'AwaitPromiseWorkflow')]
                public function handler(): iterable
                {
                    try {
                        yield Workflow::await(reject(new \RuntimeException('boom')));
                    } catch (\Throwable) {
                        return 'THREW';
                    }

                    return 'NO_THROW';
                }
            }
        );

        $this->worker->runWorkflow('AwaitPromiseWorkflow');
        $this->worker->assertWorkflowReturns('THREW');
        $this->factory->run($this->worker);
    }

    public function testEmptyAwaitFailsFast(): void
    {
        $this->addToAssertionCount(1);
        $this->worker->registerWorkflowObject(
            new
            #[Workflow\WorkflowInterface]
            class {
                #[WorkflowMethod(name: 'AwaitPromiseWorkflow')]
                public function handler(): iterable
                {
                    try {
                        yield Workflow::await();
                    } catch (\Throwable) {
                        return 'THREW';
                    }

                    return 'NO_THROW';
                }
            }
        );

        $this->worker->runWorkflow('AwaitPromiseWorkflow');
        $this->worker->assertWorkflowReturns('THREW');
        $this->factory->run($this->worker);
    }

    public function testRejectedConditionPropagates(): void
    {
        $this->addToAssertionCount(1);
        $this->worker->registerWorkflowObject(
            new
            #[Workflow\WorkflowInterface]
            class {
                #[WorkflowMethod(name: 'AwaitPromiseWorkflow')]
                public function handler(): iterable
                {
                    try {
                        $result = yield Workflow::awaitWithTimeout(5, reject(new \RuntimeException('boom')));
                    } catch (\Throwable) {
                        return 'THREW';
                    }

                    return 'RESULT:' . \var_export($result, true);
                }
            }
        );

        $this->worker->runWorkflow('AwaitPromiseWorkflow');
        $this->worker->assertWorkflowReturns('THREW');
        $this->factory->run($this->worker);
    }

    public function testMultiConditionRejectPropagates(): void
    {
        $this->addToAssertionCount(1);
        $this->worker->registerWorkflowObject(
            new
            #[Workflow\WorkflowInterface]
            class {
                #[WorkflowMethod(name: 'AwaitPromiseWorkflow')]
                public function handler(): iterable
                {
                    try {
                        yield Workflow::awaitWithTimeout(
                            5,
                            reject(new \RuntimeException('boom')),
                            static fn(): bool => false,
                        );
                    } catch (\Throwable) {
                        return 'THREW';
                    }

                    return 'NO_THROW';
                }
            }
        );

        $this->worker->runWorkflow('AwaitPromiseWorkflow');
        $this->worker->assertWorkflowReturns('THREW');
        $this->factory->run($this->worker);
    }
}
