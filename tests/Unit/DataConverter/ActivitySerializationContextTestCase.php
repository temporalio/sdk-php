<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\DataConverter;

use Temporal\Activity\ActivityInfo;
use Temporal\DataConverter\ActivitySerializationContext;
use Temporal\Workflow\WorkflowExecution;

final class ActivitySerializationContextTestCase
{
    #[\Testo\Test]
    public function testFromWorkflowActivityInfo(): void
    {
        $info = new ActivityInfo();
        $info->workflowNamespace = 'workflow-namespace';
        $info->namespace = 'workflow-namespace';
        $info->workflowExecution = new WorkflowExecution('workflow-id', 'workflow-run-id');
        $info->type->name = 'MyActivity';
        $info->taskQueue = 'queue';

        $context = ActivitySerializationContext::fromActivityInfo($info, true);

        \Testo\Assert::same($context->namespace, 'workflow-namespace');
        \Testo\Assert::same($context->workflowId, 'workflow-id');
        \Testo\Assert::same($context->activityType, 'MyActivity');
        \Testo\Assert::same($context->taskQueue, 'queue');
        \Testo\Assert::true($context->isLocal);
    }

    #[\Testo\Test]
    public function testFromStandaloneActivityInfo(): void
    {
        $info = new ActivityInfo();
        $info->workflowNamespace = '';
        $info->namespace = 'activity-namespace';
        $info->activityRunId = 'activity-run-id';
        $info->workflowExecution = new WorkflowExecution('', '');
        $info->type->name = 'MyActivity';
        $info->taskQueue = 'queue';

        $context = ActivitySerializationContext::fromActivityInfo($info, false);

        \Testo\Assert::same($context->namespace, 'activity-namespace');
        \Testo\Assert::null($context->workflowId);
        \Testo\Assert::null($context->workflowType);
        \Testo\Assert::same($context->activityType, 'MyActivity');
        \Testo\Assert::same($context->taskQueue, 'queue');
    }
}
