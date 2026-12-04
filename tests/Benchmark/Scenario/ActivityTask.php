<?php

declare(strict_types=1);

namespace Temporal\Tests\Benchmark\Scenario;

use RoadRunner\Temporal\DTO\V1\Frame;
use RoadRunner\Temporal\DTO\V1\Message;
use Temporal\Api\Common\V1\Header;
use Temporal\DataConverter\DataConverter;
use Temporal\DataConverter\EncodedValues;
use Temporal\Testing\Replay\RecordedRoadRunner;
use Temporal\Tests\Benchmark\Scenario\Activity\BenchActivity;
use Temporal\Worker\Transport\Command\Client\Request;
use Temporal\Worker\WorkerFactoryInterface;

final class ActivityTask
{
    public static function recording(): RecordedRoadRunner
    {
        $activity = BenchActivity::PREFIX . 'echo';
        $options = [
            'name' => $activity,
            'info' => [
                'TaskToken' => \base64_encode('bench-task-token'),
                'WorkflowType' => ['Name' => 'ActivityWorkflow'],
                'WorkflowNamespace' => 'default',
                'WorkflowExecution' => ['ID' => 'bench-workflow', 'RunID' => '00000000-0000-4000-8000-000000000001'],
                'ActivityID' => '1',
                'ActivityType' => ['Name' => $activity],
                'Namespace' => 'default',
                'TaskQueue' => WorkerFactoryInterface::DEFAULT_TASK_QUEUE,
                'HeartbeatTimeout' => 0,
                'ScheduledTime' => '2027-01-15T08:00:00.123456789Z',
                'StartedTime' => '2027-01-15T08:00:00.223456789Z',
                'Deadline' => '2027-01-15T08:00:10.223456789Z',
                'Attempt' => 1,
            ],
        ];
        $message = (new Message())
            ->setCommand('InvokeActivity')
            ->setOptions(\json_encode($options))
            ->setPayloads(EncodedValues::fromValues([Scenarios::PAYLOAD], DataConverter::createDefault())->toPayloads())
            ->setHeader(new Header())
            ->setTaskQueue(WorkerFactoryInterface::DEFAULT_TASK_QUEUE);
        $context = ['taskQueue' => WorkerFactoryInterface::DEFAULT_TASK_QUEUE, 'rr_id' => '', 'continue_as_new_suggested' => false];

        return new RecordedRoadRunner(
            [[(new Frame())->setMessages([$message])->serializeToString(), \json_encode($context)]],
            Request::getLastId(),
        );
    }
}
