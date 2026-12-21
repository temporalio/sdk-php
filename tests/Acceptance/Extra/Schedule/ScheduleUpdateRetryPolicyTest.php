<?php

declare(strict_types=1);

namespace Temporal\Tests\Acceptance\Extra\Schedule\ScheduleUpdateRetryPolicy;

use PHPUnit\Framework\Attributes\Test;
use Temporal\Api\Common\V1\Header;
use Temporal\Api\Common\V1\WorkflowType;
use Temporal\Api\Schedule\V1\Schedule;
use Temporal\Api\Schedule\V1\ScheduleAction;
use Temporal\Api\Schedule\V1\SchedulePolicies;
use Temporal\Api\Schedule\V1\ScheduleSpec;
use Temporal\Api\Schedule\V1\ScheduleState;
use Temporal\Api\Sdk\V1\UserMetadata;
use Temporal\Api\Taskqueue\V1\TaskQueue;
use Temporal\Api\Workflow\V1\NewWorkflowExecutionInfo;
use Temporal\Api\Workflowservice\V1\CreateScheduleRequest;
use Temporal\Client\GRPC\ServiceClientInterface;
use Temporal\Client\Schedule\ScheduleHandle;
use Temporal\Client\Schedule\Update\ScheduleUpdate;
use Temporal\Client\Schedule\Update\ScheduleUpdateInput;
use Temporal\Client\ScheduleClientInterface;
use Temporal\Client\WorkflowClientInterface;
use Temporal\Common\Uuid;
use Temporal\DataConverter\DataConverterInterface;
use Temporal\Exception\Client\WorkflowFailedException;
use Temporal\Exception\Failure\ApplicationFailure;
use Temporal\Tests\Acceptance\App\Runtime\Feature;
use Temporal\Tests\Acceptance\App\Runtime\State;
use Temporal\Tests\Acceptance\App\TestCase;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowExecution;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

class ScheduleUpdateRetryPolicyTest extends TestCase
{
    #[Test]
    public function workflowWithoutRetryPolicyDoesNotRetryAfterUpdate(
        ServiceClientInterface $serviceClient,
        ScheduleClientInterface $scheduleClient,
        WorkflowClientInterface $workflowClient,
        DataConverterInterface $converter,
        Feature $feature,
        State $runtime,
    ): void {
        $scheduleId = Uuid::v4();
        $serviceClient->CreateSchedule(
            (new CreateScheduleRequest())
                ->setNamespace($runtime->namespace)
                ->setScheduleId($scheduleId)
                ->setRequestId(Uuid::v4())
                ->setSchedule(self::scheduleWithoutRetryPolicy($feature->taskQueue, $converter)),
        );
        $handle = $scheduleClient->getHandle($scheduleId, $runtime->namespace);

        try {
            $handle->update(
                static fn(ScheduleUpdateInput $input): ScheduleUpdate => ScheduleUpdate::new(
                    $input->description->schedule,
                ),
            );
            $handle->trigger();
            $execution = self::waitForStartedWorkflow($handle);

            $this->expectException(WorkflowFailedException::class);

            $workflowClient
                ->newUntypedRunningWorkflowStub($execution->getID(), $execution->getRunID())
                ->getResult(timeout: 15);
        } finally {
            $handle->delete();
        }
    }

    private static function scheduleWithoutRetryPolicy(string $taskQueue, DataConverterInterface $converter): Schedule
    {
        $startWorkflow = (new NewWorkflowExecutionInfo())
            ->setWorkflowId(Uuid::v4())
            ->setWorkflowType((new WorkflowType())->setName('Extra_Schedule_ScheduleUpdateRetryPolicy'))
            ->setTaskQueue((new TaskQueue())->setName($taskQueue))
            ->setHeader(new Header())
            ->setUserMetadata(
                (new UserMetadata())
                    ->setSummary($converter->toPayload('summary'))
                    ->setDetails($converter->toPayload('details')),
            );

        return (new Schedule())
            ->setAction((new ScheduleAction())->setStartWorkflow($startWorkflow))
            ->setSpec(new ScheduleSpec())
            ->setPolicies(new SchedulePolicies())
            ->setState(new ScheduleState());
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
    #[WorkflowMethod('Extra_Schedule_ScheduleUpdateRetryPolicy')]
    public function run(): string
    {
        if (Workflow::getInfo()->attempt === 1) {
            throw new ApplicationFailure('first attempt failed', 'FirstAttempt', false);
        }

        return 'attempt ' . Workflow::getInfo()->attempt;
    }
}
