<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Workflow\Process;

use Temporal\Tests\Unit\AbstractUnit;
use Temporal\Tests\Unit\Framework\WorkerFactoryMock;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowMethod;

use function React\Promise\reject;
use function React\Promise\set_rejection_handler;

final class ScopeRejectedAwaitTestCase extends AbstractUnit
{
    private array $unhandled = [];

    public function testAwaitedRejectionLeavesNoUnhandledRejection(): void
    {
        $factory = WorkerFactoryMock::create();
        $worker = $factory->newWorker();
        $worker->registerWorkflowObject(
            new
            #[Workflow\WorkflowInterface]
            class {
                #[WorkflowMethod(name: 'RejectedAwait')]
                public function handler(): iterable
                {
                    try {
                        yield reject(new \RuntimeException('boom'));
                    } catch (\RuntimeException $e) {
                        return $e->getMessage();
                    }
                }
            },
        );

        $worker->runWorkflow('RejectedAwait');
        $worker->assertWorkflowReturns('boom');
        $factory->run($worker);
        unset($factory, $worker);
        \gc_collect_cycles();

        $this->assertSame([], $this->unhandled);
    }

    protected function setUp(): void
    {
        parent::setUp();
        set_rejection_handler(function (\Throwable $e): void {
            $this->unhandled[] = $e->getMessage();
        });
    }

    protected function tearDown(): void
    {
        set_rejection_handler(null);
        parent::tearDown();
    }
}
