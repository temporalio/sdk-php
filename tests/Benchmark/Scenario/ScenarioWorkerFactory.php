<?php

declare(strict_types=1);

namespace Temporal\Tests\Benchmark\Scenario;

use Temporal\Tests\Benchmark\Scenario\Activity\BenchActivity;
use Temporal\Tests\Benchmark\Scenario\Activity\BenchLocalActivity;
use Temporal\Tests\Benchmark\Scenario\Workflow\ActivityFailureWorkflow;
use Temporal\Tests\Benchmark\Scenario\Workflow\ActivityWorkflow;
use Temporal\Tests\Benchmark\Scenario\Workflow\AwaitWithTimeoutWorkflow;
use Temporal\Tests\Benchmark\Scenario\Workflow\CancellationScopesWorkflow;
use Temporal\Tests\Benchmark\Scenario\Workflow\ChildWorkflowWorkflow;
use Temporal\Tests\Benchmark\Scenario\Workflow\ContinueAsNewWorkflow;
use Temporal\Tests\Benchmark\Scenario\Workflow\EmptyWorkflow;
use Temporal\Tests\Benchmark\Scenario\Workflow\FailingWorkflow;
use Temporal\Tests\Benchmark\Scenario\Workflow\GetVersionWorkflow;
use Temporal\Tests\Benchmark\Scenario\Workflow\LocalActivityWorkflow;
use Temporal\Tests\Benchmark\Scenario\Workflow\ParallelActivitiesWorkflow;
use Temporal\Tests\Benchmark\Scenario\Workflow\SideEffectWorkflow;
use Temporal\Tests\Benchmark\Scenario\Workflow\SignalWorkflow;
use Temporal\Tests\Benchmark\Scenario\Workflow\TimerWorkflow;
use Temporal\Tests\Benchmark\Scenario\Workflow\UpdateWorkflow;
use Temporal\Tests\Benchmark\Scenario\Workflow\UpsertWorkflow;
use Temporal\WorkerFactory;

final class ScenarioWorkerFactory
{
    public static function create(): WorkerFactory
    {
        $_SERVER['RR_CODEC'] = 'protobuf';
        $factory = WorkerFactory::create();
        $factory->newWorker()
            ->registerWorkflowTypes(
                EmptyWorkflow::class,
                ActivityWorkflow::class,
                ParallelActivitiesWorkflow::class,
                LocalActivityWorkflow::class,
                ActivityFailureWorkflow::class,
                ChildWorkflowWorkflow::class,
                TimerWorkflow::class,
                CancellationScopesWorkflow::class,
                SignalWorkflow::class,
                UpdateWorkflow::class,
                AwaitWithTimeoutWorkflow::class,
                SideEffectWorkflow::class,
                GetVersionWorkflow::class,
                UpsertWorkflow::class,
                ContinueAsNewWorkflow::class,
                FailingWorkflow::class,
            )
            ->registerActivityImplementations(new BenchActivity(), new BenchLocalActivity());

        return $factory;
    }
}
