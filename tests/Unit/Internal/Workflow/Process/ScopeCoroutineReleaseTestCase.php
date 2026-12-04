<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Workflow\Process;

use Temporal\DataConverter\DataConverter;
use Temporal\DataConverter\EncodedValues;
use Temporal\Exception\DestructMemorizedInstanceException;
use Temporal\Exception\ExceptionInterceptor;
use Temporal\Interceptor\SimplePipelineProvider;
use Temporal\Internal\Declaration\WorkflowInstance;
use Temporal\Internal\ServiceContainer;
use Temporal\Internal\Transport\Request\CompleteWorkflow;
use Temporal\Internal\Workflow\Input;
use Temporal\Internal\Workflow\Process\Process;
use Temporal\Internal\Workflow\WorkflowContext;
use Temporal\Tests\Unit\AbstractUnit;
use Temporal\Tests\Unit\Framework\WorkerFactoryMock;
use Temporal\Worker\Logger\StderrLogger;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowMethod;

final class ScopeCoroutineReleaseTestCase extends AbstractUnit
{
    public function testFinishedScopeReleasesItsHandler(): void
    {
        $this->assertWorkflowReturns('null', new
        #[Workflow\WorkflowInterface]
        class {
            #[WorkflowMethod(name: 'Released')]
            public function handler(): iterable
            {
                $captured = new \stdClass();
                $reference = \WeakReference::create($captured);
                $scope = Workflow::async(static function () use ($captured): iterable {
                    yield Workflow::timer(1);
                });
                unset($captured);
                yield $scope;

                return \get_debug_type($reference->get());
            }
        });
    }

    public function testFinishedChildResultIsReadByThenAndYield(): void
    {
        $this->assertWorkflowReturns('then c, yield c', new
        #[Workflow\WorkflowInterface]
        class {
            #[WorkflowMethod(name: 'Released')]
            public function handler(): iterable
            {
                $log = [];
                $child = Workflow::async(static fn(): string => 'c');
                yield Workflow::timer(1);
                $child->then(static function (string $value) use (&$log): void {
                    $log[] = "then $value";
                });
                $log[] = 'yield ' . (yield $child);

                return \implode(', ', $log);
            }
        });
    }

    public function testCancelAfterCompletionKeepsTheResult(): void
    {
        $this->assertWorkflowReturns('then c', new
        #[Workflow\WorkflowInterface]
        class {
            #[WorkflowMethod(name: 'Released')]
            public function handler(): iterable
            {
                $log = [];
                $child = Workflow::async(static fn(): string => 'c');
                yield Workflow::timer(1);
                $child->cancel();
                $child->then(static function (string $value) use (&$log): void {
                    $log[] = "then $value";
                });

                return \implode(', ', $log);
            }
        });
    }

    public function testDestroyAfterCompletionKeepsTheCompletion(): void
    {
        $factory = new WorkerFactoryMock(DataConverter::createDefault());
        $services = ServiceContainer::fromWorkerFactory(
            $factory,
            ExceptionInterceptor::createDefault(),
            new SimplePipelineProvider(),
            new StderrLogger(),
        );
        $workflow = new
        #[Workflow\WorkflowInterface]
        class {
            #[WorkflowMethod(name: 'Completed')]
            public function handler(): string
            {
                return 'completed';
            }
        };
        $instance = new WorkflowInstance($services->workflowsReader->fromObject($workflow), $workflow);
        $process = new Process($services, 'run-id', $instance);
        $process->initAndStart(
            new WorkflowContext($services, $services->client, $instance, new Input(), EncodedValues::empty()),
            $instance,
            false,
        );

        $process->cancel(new DestructMemorizedInstanceException());
        $process->destroy();

        $completions = [];
        foreach ($factory->getQueue() as $command) {
            if ($command instanceof CompleteWorkflow) {
                $completions[] = $command->getPayloads()->getValue(0);
            }
        }
        $this->assertSame(['completed'], $completions);
    }

    private function assertWorkflowReturns(string $result, object $workflow): void
    {
        $factory = WorkerFactoryMock::create();
        $worker = $factory->newWorker();
        $worker->registerWorkflowObject($workflow);
        $worker->runWorkflow('Released');
        $worker->expectTimer(1);
        $worker->assertWorkflowReturns($result);
        $factory->run($worker);
        $this->addToAssertionCount(1);
    }
}
