<?php

declare(strict_types=1);

namespace Temporal\Tests\Benchmark\Scenario;

use Temporal\Tests\Benchmark\Scenario\Activity\BenchActivity;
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

final class Scenarios
{
    public const PAYLOAD = 'payload-payload-payload-payload-payload-payload-payload-payload-payload-payload-payload-payload-1234';
    private const ACTIVITIES_PER_1K_EVENTS = 166;
    private const ACTIVITIES_PER_10K_EVENTS = 1666;

    /**
     * @return array<non-empty-string, Scenario>
     */
    public static function all(): array
    {
        return [
            'workflow' => new Scenario(EmptyWorkflow::class, [self::PAYLOAD]),
            'activity' => new Scenario(ActivityWorkflow::class, [1, self::PAYLOAD]),
            'activities_10' => new Scenario(ActivityWorkflow::class, [10, self::PAYLOAD]),
            'parallel_activities_10' => new Scenario(ParallelActivitiesWorkflow::class, [10, self::PAYLOAD]),
            'local_activities_10' => new Scenario(LocalActivityWorkflow::class, [10, self::PAYLOAD]),
            'activity_failure' => new Scenario(ActivityFailureWorkflow::class, failingActivity: BenchActivity::PREFIX . 'fail'),
            'child_workflow' => new Scenario(ChildWorkflowWorkflow::class, [1, self::PAYLOAD]),
            'child_workflows_10' => new Scenario(ChildWorkflowWorkflow::class, [10, self::PAYLOAD]),
            'timer' => new Scenario(TimerWorkflow::class, [1]),
            'timers_10' => new Scenario(TimerWorkflow::class, [10]),
            'cancellation_scopes_10' => new Scenario(CancellationScopesWorkflow::class, [10]),
            'signals_10' => new Scenario(SignalWorkflow::class, [10], self::repeat(10, Inbound::signal('add', self::PAYLOAD))),
            'updates_10' => new Scenario(UpdateWorkflow::class, [10], self::repeat(10, Inbound::update('add', self::PAYLOAD))),
            'queries_10' => new Scenario(
                SignalWorkflow::class,
                [1],
                [...self::repeat(10, Inbound::query('received')), [Inbound::signal('add', self::PAYLOAD)]],
            ),
            'await_with_timeout' => new Scenario(AwaitWithTimeoutWorkflow::class, rounds: [[Inbound::signal('finish')]]),
            'side_effects_10' => new Scenario(SideEffectWorkflow::class, [10, self::PAYLOAD]),
            'get_version_10' => new Scenario(GetVersionWorkflow::class, [10]),
            'upsert_memo_and_search_attributes_10' => new Scenario(UpsertWorkflow::class, [10, self::PAYLOAD]),
            'continue_as_new' => new Scenario(ContinueAsNewWorkflow::class, [self::PAYLOAD], outcome: Outcome::ContinuedAsNew),
            'workflow_failure' => new Scenario(FailingWorkflow::class, [self::PAYLOAD], outcome: Outcome::Failed),
            'workflow_cancel' => new Scenario(TimerWorkflow::class, [1], [[Inbound::cancel()]], Outcome::Failed),
        ];
    }

    /**
     * @return array<non-empty-string, Scenario>
     */
    public static function longHistories(): array
    {
        return [
            '1k_events' => new Scenario(ActivityWorkflow::class, [self::ACTIVITIES_PER_1K_EVENTS, self::PAYLOAD]),
            '1k_events_replay' => new Scenario(ActivityWorkflow::class, [self::ACTIVITIES_PER_1K_EVENTS, self::PAYLOAD], replay: true),
            '10k_events' => new Scenario(ActivityWorkflow::class, [self::ACTIVITIES_PER_10K_EVENTS, self::PAYLOAD]),
            '10k_events_replay' => new Scenario(ActivityWorkflow::class, [self::ACTIVITIES_PER_10K_EVENTS, self::PAYLOAD], replay: true),
        ];
    }

    public static function get(string $name): Scenario
    {
        return self::all()[$name] ?? self::longHistories()[$name];
    }

    /**
     * @return list<list<Inbound>>
     */
    private static function repeat(int $times, Inbound $inbound): array
    {
        return \array_fill(0, $times, [$inbound]);
    }
}
