<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Framework;

use Temporal\DataConverter\ValuesInterface;
use Temporal\Tests\Unit\AbstractUnit;
use Temporal\Worker\WorkerFactoryInterface;
use Temporal\Worker\WorkerInterface;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowMethod;


/**
 * @internal
 */
final class WorkerTestCase extends AbstractUnit
{
    private WorkerFactoryInterface $factory;

    /** @var WorkerMock|WorkerInterface */
    private $worker;

    #[\Testo\Test]
    public function testRunWorker(): void
    {
        $this->worker->registerWorkflowObject(
            new
            #[Workflow\WorkflowInterface]
            class {
                #[WorkflowMethod(name: 'SimpleWorkflow')]
                public function handler(): iterable
                {
                    $result = yield Workflow::awaitWithTimeout(5, static fn() => false);
                    \Testo\Assert::false($result);
                    return $result;
                }
            },
        );

        $this->worker->runWorkflow('SimpleWorkflow');
        $this->worker->expectTimer(5);
        $this->factory->run($this->worker);
    }

    #[\Testo\Test]
    public function testDynamicWorkflowReceivesActualTypeAndRawArguments(): void
    {
        $this->worker->registerWorkflowObject(
            new
            #[Workflow\WorkflowInterface]
            class {
                #[WorkflowMethod(name: 'DynamicWorkflow', dynamic: true)]
                public function handler(ValuesInterface $arguments): array
                {
                    return [
                        Workflow::getInfo()->type->name,
                        $arguments->getValues(),
                    ];
                }
            },
        );

        $this->worker->runWorkflow('RuntimeDefinedWorkflow', 'alpha', 42);
        $this->worker->assertWorkflowReturns(['RuntimeDefinedWorkflow', ['alpha', 42]]);

        $this->factory->run($this->worker);
        \Testo\Assert::count($this->worker->getWorkflows(), 1);
    }

    #[\Testo\Test]
    public function testNamedWorkflowTakesPrecedenceOverDynamicWorkflow(): void
    {
        $this->worker->registerWorkflowObject(
            new
            #[Workflow\WorkflowInterface]
            class {
                #[WorkflowMethod(name: 'DynamicWorkflow', dynamic: true)]
                public function handler(ValuesInterface $arguments): string
                {
                    return 'dynamic';
                }
            },
        );
        $this->worker->registerWorkflowObject(
            new
            #[Workflow\WorkflowInterface]
            class {
                #[WorkflowMethod(name: 'NamedWorkflow')]
                public function handler(): string
                {
                    return 'named';
                }
            },
        );

        $this->worker->runWorkflow('NamedWorkflow');
        $this->worker->assertWorkflowReturns('named');

        $this->factory->run($this->worker);
        \Testo\Assert::count($this->worker->getWorkflows(), 2);
    }

    #[\Testo\Test]
    public function testEachWorkerCanRegisterOneDynamicWorkflow(): void
    {
        $secondWorker = $this->factory->newWorker('other-task-queue');

        $this->worker->registerWorkflowObject(
            new
            #[Workflow\WorkflowInterface]
            class {
                #[WorkflowMethod(name: 'DynamicWorkflow', dynamic: true)]
                public function handler(): void {}
            },
        );
        $secondWorker->registerWorkflowTypes(PerWorkerDynamicWorkflow::class);

        \Testo\Assert::count($this->worker->getWorkflows(), 1);
        \Testo\Assert::count($secondWorker->getWorkflows(), 1);
    }

    #[\Testo\Lifecycle\BeforeTest]
    protected function setUp(): void
    {
        $this->factory = WorkerFactoryMock::create();
        $this->worker = $this->factory->newWorker();
    }
}

#[Workflow\WorkflowInterface]
final class PerWorkerDynamicWorkflow
{
    #[WorkflowMethod(name: 'DynamicWorkflow', dynamic: true)]
    public function handler(): void {}
}
