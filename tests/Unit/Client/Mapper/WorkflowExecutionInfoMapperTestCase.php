<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Client\Mapper;

use Google\Protobuf\Timestamp;
use Temporal\Api\Common\V1\Memo;
use Temporal\Api\Common\V1\SearchAttributes;
use Temporal\Api\Common\V1\WorkflowExecution;
use Temporal\Api\Common\V1\WorkflowType;
use Temporal\Api\Workflow\V1\ResetPoints;
use Temporal\Api\Workflow\V1\WorkflowExecutionInfo;
use Temporal\DataConverter\DataConverter;
use Temporal\DataConverter\EncodedCollection;
use Temporal\Internal\Mapper\WorkflowExecutionInfoMapper;
use Temporal\Workflow\ResetPointInfo;
use Temporal\Workflow\WorkflowExecutionStatus;

final class WorkflowExecutionInfoMapperTestCase
{
    #[\Testo\Test]
    public function testFromPayload(): void
    {
        $mapper = $this->createMapper();

        $info = $mapper->fromMessage(
            new WorkflowExecutionInfo([
                'execution' => new WorkflowExecution([
                    'workflow_id' => '6007db2e-4beb-4d81-94ee-98cbd19f9c3c',
                    'run_id' => '9ebb5672-b0cd-474e-b008-9a14e3591863',
                ]),
                'type' => new WorkflowType(['name' => 'HistoryLengthWorkflow']),
                'start_time' => new Timestamp(['seconds' => \strtotime('2021-01-01T00:00:00.000000Z')]),
                'close_time' => new Timestamp(['seconds' => \strtotime('2021-02-01T00:00:00.000000Z')]),
                'status' => WorkflowExecutionStatus::Completed->value,
                'history_length' => 15,
                'parent_namespace_id' => 'parentNamespaceId',
                'parent_execution' => new WorkflowExecution([
                    'workflow_id' => 'f81c8119-d53a-4100-9d53-7dabac8849c2',
                    'run_id' => 'bcf079a9-e6f3-4040-93e8-ca185650a04e',
                ]),
                'execution_time' => new Timestamp(['seconds' => \strtotime('2021-01-01T00:00:00.000000Z')]),
                'memo' => (new Memo())
                    ->setFields(EncodedCollection::fromValues([
                        'mem1' => 'value1',
                        'mem2' => 'value2',
                    ], DataConverter::createDefault())->toPayloadArray()),
                'search_attributes' => (new SearchAttributes())
                    ->setIndexedFields(EncodedCollection::fromValues([
                        'attr1' => 'value1',
                        'attr2' => 'value2',
                    ], DataConverter::createDefault())->toPayloadArray()),
                'auto_reset_points' => (new ResetPoints())
                    ->setPoints([
                        (new \Temporal\Api\Workflow\V1\ResetPointInfo())
                            ->setRunId('runId')
                            ->setFirstWorkflowTaskCompletedId(1)
                            ->setCreateTime(new Timestamp(['seconds' => \strtotime('2021-01-01T00:00:00.000000Z')]))
                            ->setResettable(true)
                            ->setBinaryChecksum('binaryChecksum')
                    ]),
                'task_queue' => 'taskQueue',
                'state_transition_count' => 1,
                'history_size_bytes' => 1,
                'most_recent_worker_version_stamp' => (new \Temporal\Api\Common\V1\WorkerVersionStamp())
                    ->setBuildId('buildId')
                    ->setUseVersioning(true),
            ]),
        );

        \Testo\Assert::same($info->execution->getID(), '6007db2e-4beb-4d81-94ee-98cbd19f9c3c');
        \Testo\Assert::same($info->execution->getRunID(), '9ebb5672-b0cd-474e-b008-9a14e3591863');
        \Testo\Assert::same($info->type->name, 'HistoryLengthWorkflow');
        \Testo\Assert::same($info->startTime->format('Y-m-d\TH:i:s.u\Z'), '2021-01-01T00:00:00.000000Z');
        \Testo\Assert::same($info->closeTime->format('Y-m-d\TH:i:s.u\Z'), '2021-02-01T00:00:00.000000Z');
        \Testo\Assert::same($info->status, WorkflowExecutionStatus::Completed);
        \Testo\Assert::same($info->historyLength, 15);
        \Testo\Assert::same($info->parentNamespaceId, 'parentNamespaceId');
        \Testo\Assert::same($info->parentExecution->getID(), 'f81c8119-d53a-4100-9d53-7dabac8849c2');
        \Testo\Assert::same($info->parentExecution->getRunID(), 'bcf079a9-e6f3-4040-93e8-ca185650a04e');
        \Testo\Assert::same($info->executionTime->format('Y-m-d\TH:i:s.u\Z'), '2021-01-01T00:00:00.000000Z');
        \Testo\Assert::same($info->memo->count(), 2);
        \Testo\Assert::equals($info->memo->getValues(), ['mem1' => 'value1', 'mem2' => 'value2']);
        \Testo\Assert::equals($info->searchAttributes->getValues(), ['attr1' => 'value1', 'attr2' => 'value2']);
        \Testo\Assert::same($info->taskQueue, 'taskQueue');
        \Testo\Assert::same($info->stateTransitionCount, 1);
        \Testo\Assert::count($info->autoResetPoints, 1);
        \Testo\Assert::instanceOf($info->autoResetPoints[0], ResetPointInfo::class);
        \Testo\Assert::same($info->autoResetPoints[0]->runId, 'runId');
        \Testo\Assert::same($info->autoResetPoints[0]->firstWorkflowTaskCompletedId, 1);
        \Testo\Assert::same($info->autoResetPoints[0]->createTime->format('Y-m-d\TH:i:s.u\Z'), '2021-01-01T00:00:00.000000Z');
        \Testo\Assert::true($info->autoResetPoints[0]->resettable);
        \Testo\Assert::same($info->autoResetPoints[0]->binaryChecksum, 'binaryChecksum');
        \Testo\Assert::same($info->historySizeBytes, 1);
        \Testo\Assert::same($info->mostRecentWorkerVersionStamp->buildId, 'buildId');
        \Testo\Assert::true($info->mostRecentWorkerVersionStamp->useVersioning);
    }

    #[\Testo\Test]
    public function testFromPayloadWithPausedStatus(): void
    {
        $info = $this->createMapper()->fromMessage(
            new WorkflowExecutionInfo([
                'execution' => new WorkflowExecution(['workflow_id' => 'workflowId', 'run_id' => 'runId']),
                'type' => new WorkflowType(['name' => 'PausedWorkflow']),
                'status' => \Temporal\Api\Enums\V1\WorkflowExecutionStatus::WORKFLOW_EXECUTION_STATUS_PAUSED,
            ]),
        );

        \Testo\Assert::same($info->status, WorkflowExecutionStatus::Paused);
    }

    private function createMapper(): WorkflowExecutionInfoMapper
    {
        return new WorkflowExecutionInfoMapper(
            DataConverter::createDefault(),
        );
    }
}
