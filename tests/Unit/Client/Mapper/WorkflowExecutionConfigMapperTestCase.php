<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Client\Mapper;

use Google\Protobuf\Duration;
use PHPUnit\Framework\TestCase;
use Temporal\Api\Taskqueue\V1\TaskQueue as TaskQueueMessage;
use Temporal\Api\Workflow\V1\WorkflowExecutionConfig;
use Temporal\DataConverter\DataConverter;
use Temporal\Internal\Mapper\WorkflowExecutionConfigMapper;

final class WorkflowExecutionConfigMapperTestCase extends TestCase
{
    public function testFromMessageMapsEachTimeoutFromItsOwnField(): void
    {
        $mapper = new WorkflowExecutionConfigMapper(DataConverter::createDefault());

        $config = $mapper->fromMessage(
            (new WorkflowExecutionConfig())
                ->setTaskQueue((new TaskQueueMessage())->setName('my-tq'))
                ->setWorkflowExecutionTimeout((new Duration())->setSeconds(30))
                ->setWorkflowRunTimeout((new Duration())->setSeconds(20))
                ->setDefaultWorkflowTaskTimeout((new Duration())->setSeconds(10)),
        );

        self::assertSame('my-tq', $config->taskQueue->name);
        self::assertSame(30, $config->workflowExecutionTimeout->s);
        self::assertSame(20, $config->workflowRunTimeout->s);
        self::assertSame(10, $config->defaultWorkflowTaskTimeout->s);
    }
}
