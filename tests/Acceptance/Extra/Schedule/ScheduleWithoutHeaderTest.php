<?php

declare(strict_types=1);

namespace Temporal\Tests\Acceptance\Extra\Schedule\ScheduleWithoutHeader;

use PHPUnit\Framework\Attributes\Test;
use Temporal\Api\Common\V1\WorkflowType;
use Temporal\Api\Schedule\V1\Schedule;
use Temporal\Api\Schedule\V1\ScheduleAction;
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
use Temporal\Common\Uuid;
use Temporal\DataConverter\DataConverter;
use Temporal\Tests\Acceptance\App\Runtime\State;
use Temporal\Tests\Acceptance\App\TestCase;

class ScheduleWithoutHeaderTest extends TestCase
{
    #[Test]
    public function describe(
        ServiceClientInterface $serviceClient,
        ScheduleClientInterface $client,
        State $runtime,
    ): void {
        $handle = $this->createScheduleWithoutHeader($serviceClient, $client, $runtime->namespace);

        try {
            $action = $handle->describe()->schedule->action;

            self::assertSame('TestWorkflow', $action->workflowType->name);
            self::assertCount(0, $action->header);
        } finally {
            $handle->delete();
        }
    }

    #[Test]
    public function update(
        ServiceClientInterface $serviceClient,
        ScheduleClientInterface $client,
        State $runtime,
    ): void {
        $handle = $this->createScheduleWithoutHeader($serviceClient, $client, $runtime->namespace);

        try {
            $handle->update(static function (ScheduleUpdateInput $input): ScheduleUpdate {
                $schedule = $input->description->schedule;
                return ScheduleUpdate::new($schedule->withState($schedule->state->withNotes('updated')));
            });

            self::assertSame('updated', $handle->describe()->schedule->state->notes);
        } finally {
            $handle->delete();
        }
    }

    private function createScheduleWithoutHeader(
        ServiceClientInterface $serviceClient,
        ScheduleClientInterface $client,
        string $namespace,
    ): ScheduleHandle {
        $scheduleId = Uuid::v4();
        $converter = DataConverter::createDefault();
        $startWorkflow = (new NewWorkflowExecutionInfo())
            ->setWorkflowId('workflow-' . $scheduleId)
            ->setWorkflowType((new WorkflowType())->setName('TestWorkflow'))
            ->setTaskQueue((new TaskQueue())->setName('default'))
            ->setUserMetadata(
                (new UserMetadata())
                    ->setSummary($converter->toPayload('test summary'))
                    ->setDetails($converter->toPayload('test details')),
            );

        $serviceClient->CreateSchedule(
            (new CreateScheduleRequest())
                ->setNamespace($namespace)
                ->setScheduleId($scheduleId)
                ->setRequestId(Uuid::v4())
                ->setSchedule(
                    (new Schedule())
                        ->setSpec(new ScheduleSpec())
                        ->setState((new ScheduleState())->setPaused(true))
                        ->setAction((new ScheduleAction())->setStartWorkflow($startWorkflow)),
                ),
        );

        return $client->getHandle($scheduleId, $namespace);
    }
}
