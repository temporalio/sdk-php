<?php

declare(strict_types=1);

namespace Temporal\Tests\Benchmark\Scenario;

use PhpBench\Attributes\BeforeMethods;
use PhpBench\Attributes\Iterations;
use PhpBench\Attributes\ParamProviders;
use PhpBench\Attributes\Revs;
use PhpBench\Attributes\Warmup;
use RoadRunner\Temporal\DTO\V1\Frame;
use Temporal\Testing\Replay\RecordedRoadRunner;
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
use Temporal\Worker\Transport\Command\Client\Request;
use Temporal\WorkerFactory;

#[Revs(100)]
#[Iterations(10)]
#[Warmup(10)]
#[BeforeMethods('prepare')]
final class ScenarioBench
{
    private const FIRST_REQUEST_ID = 1_000_000;
    private const PAYLOAD = 'payload-payload-payload-payload-payload-payload-payload-payload-payload-payload-payload-payload-1234';

    private WorkerFactory $factory;

    /** @var list<array{string, string}> */
    private array $batches;

    public function provideScenarios(): iterable
    {
        yield 'workflow' => self::workflow('EmptyWorkflow', [self::PAYLOAD]);
        yield 'activity' => self::workflow('ActivityWorkflow', [1, self::PAYLOAD]);
        yield 'activities_10' => self::workflow('ActivityWorkflow', [10, self::PAYLOAD]);
        yield 'parallel_activities_10' => self::workflow('ParallelActivitiesWorkflow', [10, self::PAYLOAD]);
        yield 'local_activities_10' => self::workflow('LocalActivityWorkflow', [10, self::PAYLOAD]);
        yield 'activity_failure' => self::workflow('ActivityFailureWorkflow', []);
        yield 'child_workflow' => self::workflow('ChildWorkflowWorkflow', [1, self::PAYLOAD]);
        yield 'child_workflows_10' => self::workflow('ChildWorkflowWorkflow', [10, self::PAYLOAD]);
        yield 'timer' => self::workflow('TimerWorkflow', [1]);
        yield 'timers_10' => self::workflow('TimerWorkflow', [10]);
        yield 'cancellation_scopes_10' => self::workflow('CancellationScopesWorkflow', [10]);
        yield 'signals_10' => self::workflow('SignalWorkflow', [10], self::repeat(10, ['InvokeSignal', 'add', self::PAYLOAD]));
        yield 'updates_10' => self::workflow('UpdateWorkflow', [10], self::repeat(10, ['InvokeUpdate', 'add', self::PAYLOAD]));
        yield 'queries_10' => self::workflow(
            'SignalWorkflow',
            [1],
            [...self::repeat(10, ['InvokeQuery', 'received']), [['InvokeSignal', 'add', self::PAYLOAD]]],
        );
        yield 'await_with_timeout' => self::workflow('AwaitWithTimeoutWorkflow', [], [[['InvokeSignal', 'finish']]]);
        yield 'side_effects_10' => self::workflow('SideEffectWorkflow', [10, self::PAYLOAD]);
        yield 'get_version_10' => self::workflow('GetVersionWorkflow', [10]);
        yield 'upsert_memo_and_search_attributes_10' => self::workflow('UpsertWorkflow', [10, self::PAYLOAD]);
        yield 'continue_as_new' => self::workflow('ContinueAsNewWorkflow', [self::PAYLOAD], [], 'continued_as_new');
        yield 'workflow_failure' => self::workflow('FailingWorkflow', [self::PAYLOAD], [], 'failed');
        yield 'workflow_cancel' => self::workflow('TimerWorkflow', [1], [[['CancelWorkflow']]], 'failed');
        yield 'activity_task' => [
            'activity' => 'BenchActivity.echo',
            'input' => [self::PAYLOAD],
            'outcome' => 'activity_completed',
        ];
    }

    public function prepare(array $scenario): void
    {
        $_SERVER['RR_CODEC'] = 'protobuf';
        $this->factory = WorkerFactory::create();
        $this->factory->newWorker(SimulatedRoadRunner::TASK_QUEUE)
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

        $simulation = new SimulatedRoadRunner($scenario);
        $replays = [];
        foreach ([$simulation, null, null] as $host) {
            $host ??= $replays[] = new RecordedRoadRunner($simulation->batches, self::FIRST_REQUEST_ID);
            Request::resetLastId(self::FIRST_REQUEST_ID);
            $this->factory->run($host);
        }
        if ($simulation->outcome !== $scenario['outcome']) {
            throw new \RuntimeException(\sprintf('The scenario ended as %s, not %s', $simulation->outcome ?? 'nothing', $scenario['outcome']));
        }
        foreach ($replays as $replay) {
            if (self::withoutStackTraces($replay->outputs) !== self::withoutStackTraces($simulation->outputs)) {
                throw new \RuntimeException('The replay sent other frames than the simulation');
            }
        }
        $this->batches = $simulation->batches;
    }

    public function provideLongHistories(): iterable
    {
        foreach ([166 => '1k', 1666 => '10k'] as $activities => $events) {
            yield "{$events}_events" => self::workflow('ActivityWorkflow', [$activities, self::PAYLOAD]);
            yield "{$events}_events_replay" => ['replay' => true] + self::workflow('ActivityWorkflow', [$activities, self::PAYLOAD]);
        }
    }

    #[ParamProviders('provideScenarios')]
    public function benchScenario(): void
    {
        $this->factory->run(new RecordedRoadRunner($this->batches, self::FIRST_REQUEST_ID));
    }

    /**
     * @param list<string> $frames
     * @return list<string>
     */
    #[ParamProviders('provideLongHistories')]
    #[Revs(3)]
    #[Iterations(5)]
    #[Warmup(1)]
    public function benchLongHistory(): void
    {
        $this->factory->run(new RecordedRoadRunner($this->batches, self::FIRST_REQUEST_ID));
    }

    /**
     * @param list<string> $frames
     * @return list<string>
     */
    private static function withoutStackTraces(array $frames): array
    {
        $result = [];
        foreach ($frames as $frame) {
            $decoded = new Frame();
            $decoded->mergeFromString($frame);
            foreach ($decoded->getMessages() as $message) {
                for ($failure = $message->getFailure(); $failure !== null; $failure = $failure->getCause()) {
                    $failure->setStackTrace('');
                }
            }
            $result[] = $decoded->serializeToString();
        }

        return $result;
    }

    private static function workflow(string $type, array $input, array $inbound = [], string $outcome = 'completed'): array
    {
        return ['workflow' => $type, 'input' => $input, 'inbound' => $inbound, 'outcome' => $outcome];
    }

    private static function repeat(int $times, array $request): array
    {
        return \array_fill(0, $times, [$request]);
    }
}
