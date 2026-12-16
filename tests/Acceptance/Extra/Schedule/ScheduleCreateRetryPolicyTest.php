<?php

declare(strict_types=1);

namespace Temporal\Tests\Acceptance\Extra\Schedule\ScheduleCreateRetryPolicy;

use PHPUnit\Framework\Attributes\Test;
use Temporal\Client\Schedule\Action\StartWorkflowAction;
use Temporal\Client\Schedule\Schedule;
use Temporal\Client\Schedule\ScheduleHandle;
use Temporal\Client\ScheduleClientInterface;
use Temporal\Client\WorkflowClientInterface;
use Temporal\Exception\Client\WorkflowFailedException;
use Temporal\Exception\Failure\ApplicationFailure;
use Temporal\Tests\Acceptance\App\Runtime\Feature;
use Temporal\Tests\Acceptance\App\TestCase;
use Temporal\Worker\FeatureFlags;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowExecution;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

class ScheduleCreateRetryPolicyTest extends TestCase
{
    #[Test]
    public function failedWorkflowRetriesWhenFlagIsOff(
        ScheduleClientInterface $scheduleClient,
        WorkflowClientInterface $workflowClient,
        Feature $feature,
    ): void {
        $handle = self::createSchedule($scheduleClient, $feature->taskQueue, omitDefaultRetryPolicy: false);

        try {
            $this->assertSame('attempt 2', self::triggerAndGetResult($handle, $workflowClient));
        } finally {
            $handle->delete();
        }
    }

    #[Test]
    public function failedWorkflowDoesNotRetryWhenFlagIsOn(
        ScheduleClientInterface $scheduleClient,
        WorkflowClientInterface $workflowClient,
        Feature $feature,
    ): void {
        $handle = self::createSchedule($scheduleClient, $feature->taskQueue, omitDefaultRetryPolicy: true);

        try {
            $this->expectException(WorkflowFailedException::class);

            self::triggerAndGetResult($handle, $workflowClient);
        } finally {
            $handle->delete();
        }
    }

    private static function createSchedule(
        ScheduleClientInterface $client,
        string $taskQueue,
        bool $omitDefaultRetryPolicy,
    ): ScheduleHandle {
        $flagBackup = FeatureFlags::$omitDefaultScheduleRetryPolicy;
        FeatureFlags::$omitDefaultScheduleRetryPolicy = $omitDefaultRetryPolicy;

        try {
            return $client->createSchedule(
                Schedule::new()->withAction(
                    StartWorkflowAction::new('Extra_Schedule_ScheduleCreateRetryPolicy')->withTaskQueue($taskQueue),
                ),
            );
        } finally {
            FeatureFlags::$omitDefaultScheduleRetryPolicy = $flagBackup;
        }
    }

    private static function triggerAndGetResult(ScheduleHandle $handle, WorkflowClientInterface $client): mixed
    {
        $handle->trigger();
        $execution = self::waitForStartedWorkflow($handle);

        return $client
            ->newUntypedRunningWorkflowStub($execution->getID(), $execution->getRunID())
            ->getResult(timeout: 15);
    }

    private static function waitForStartedWorkflow(ScheduleHandle $handle): WorkflowExecution
    {
        $deadline = \microtime(true) + 10;
        while (\microtime(true) < $deadline) {
            $actions = $handle->describe()->info->recentActions;
            if ($actions !== []) {
                return $actions[0]->startWorkflowResult;
            }

            \usleep(100_000);
        }

        throw new \RuntimeException('The schedule did not start the workflow.');
    }
}

#[WorkflowInterface]
class FeatureWorkflow
{
    #[WorkflowMethod('Extra_Schedule_ScheduleCreateRetryPolicy')]
    public function run(): string
    {
        if (Workflow::getInfo()->attempt === 1) {
            throw new ApplicationFailure('first attempt failed', 'FirstAttempt', false);
        }

        return 'attempt ' . Workflow::getInfo()->attempt;
    }
}
