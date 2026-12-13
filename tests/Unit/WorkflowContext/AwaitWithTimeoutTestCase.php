<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\WorkflowContext;

use Temporal\Tests\Unit\Framework\WorkerFactoryMock;
use Temporal\Tests\Unit\Framework\WorkerMock;
use Temporal\Tests\Unit\AbstractUnit;
use Temporal\Worker\WorkerFactoryInterface;
use Temporal\Worker\WorkerInterface;
use Temporal\Workflow;
use Temporal\Workflow\AwaitOptions;
use Temporal\Workflow\TimerOptions;
use Temporal\Workflow\WorkflowMethod;


final class AwaitWithTimeoutTestCase extends AbstractUnit
{
    private WorkerFactoryInterface $factory;
    /** @var WorkerMock|WorkerInterface */
    private $worker;

    #[\Testo\Lifecycle\BeforeTest]
    protected function setUp(): void
    {
        $this->factory = WorkerFactoryMock::create();
        $this->worker = $this->factory->newWorker();
    }

    #[\Testo\Test]
    public function testAwaitWithTimeoutReturnsFalseIfTimeoutWasOff(): void
    {
        $this->worker->registerWorkflowObject(
            new
            #[Workflow\WorkflowInterface]
            class {
                #[WorkflowMethod(name: 'AwaitWorkflow')]
                public function handler(): iterable
                {
                    $result = yield Workflow::awaitWithTimeout(5, fn() => false);
                    \Testo\Assert::false($result);
                    return 'OK';
                }
            }
        );

        $this->worker->runWorkflow('AwaitWorkflow');
        $this->worker->assertWorkflowReturns('OK');
        $this->factory->run($this->worker);
    }

    #[\Testo\Assert\ExpectNoAssertions]
    #[\Testo\Test]
    public function testAwaitWithTimeoutStartsTimerWithConditionIsNotMet(): void
    {
        // We don't have native PHPUnit assertions in this scenario

        $this->worker->registerWorkflowObject(
            new
            #[Workflow\WorkflowInterface]
            class {
                #[WorkflowMethod(name: 'AwaitWorkflow')]
                public function handler(): iterable
                {
                    yield Workflow::awaitWithTimeout(5, fn() => false);
                    return 'OK';
                }
            }
        );

        $this->worker->runWorkflow('AwaitWorkflow');
        $this->worker->expectTimer(5);
        $this->worker->assertWorkflowReturns('OK');
        $this->factory->run($this->worker);
    }

    #[\Testo\Test]
    public function testAwaitWithTimeoutReturnsTrueWithMetCondition(): void
    {
        $this->worker->registerWorkflowObject(
            new
            #[Workflow\WorkflowInterface]
            class {
                #[WorkflowMethod(name: 'AwaitWorkflow')]
                public function handler(): iterable
                {
                    $result = yield Workflow::awaitWithTimeout(5, fn() => true);
                    \Testo\Assert::true($result);
                    return 'OK';
                }
            }
        );

        $this->worker->runWorkflow('AwaitWorkflow');
        $this->worker->assertWorkflowReturns('OK');
        $this->factory->run($this->worker);
    }

    #[\Testo\Test]
    public function testTimerIsCanceledOnceConditionIsMet(): void
    {
        $this->worker->registerWorkflowObject(
            new
            #[Workflow\WorkflowInterface]
            class {
                private bool $doCancel = false;
                #[WorkflowMethod(name: 'AwaitWorkflow')]
                public function handler(): iterable
                {
                    $result = yield Workflow::awaitWithTimeout(
                        50,
                        fn () => $this->doCancel,
                    );
                    \Testo\Assert::true($result);

                    if ($this->doCancel) {
                        return 'CANCEL';
                    }

                    return 'OK';
                }

                #[Workflow\SignalMethod]
                public function cancel(): void
                {
                    $this->doCancel = true;
                }
            }
        );

        $this->worker->runWorkflow('AwaitWorkflow');
        $this->worker->sendSignal('AwaitWorkflow', 'cancel');
        $this->worker->assertWorkflowReturns('CANCEL');

        $this->factory->run($this->worker);
    }

    #[\Testo\Assert\ExpectNoAssertions]
    #[\Testo\Test]
    public function testAwaitWithTimeoutStartsTimerWithSummaryFromAwaitOptions(): void
    {
        // We don't have native PHPUnit assertions in this scenario

        $this->worker->registerWorkflowObject(
            new
            #[Workflow\WorkflowInterface]
            class {
                #[WorkflowMethod(name: 'AwaitWorkflow')]
                public function handler(): iterable
                {
                    yield Workflow::awaitWithTimeout(
                        AwaitOptions::new(5)->withTimerOptions(
                            TimerOptions::new()->withSummary('await-summary'),
                        ),
                        fn() => false,
                    );
                    return 'OK';
                }
            }
        );

        $this->worker->runWorkflow('AwaitWorkflow');
        $this->worker->expectTimer(5, 'await-summary');
        $this->worker->assertWorkflowReturns('OK');
        $this->factory->run($this->worker);
    }

    #[\Testo\Test]
    public function testAwaitWithTimeoutAcceptsAwaitOptionsWithoutTimerOptions(): void
    {
        $this->worker->registerWorkflowObject(
            new
            #[Workflow\WorkflowInterface]
            class {
                #[WorkflowMethod(name: 'AwaitWorkflow')]
                public function handler(): iterable
                {
                    $result = yield Workflow::awaitWithTimeout(AwaitOptions::new(5), fn() => true);
                    \Testo\Assert::true($result);
                    return 'OK';
                }
            }
        );

        $this->worker->runWorkflow('AwaitWorkflow');
        $this->worker->assertWorkflowReturns('OK');
        $this->factory->run($this->worker);
    }
}
