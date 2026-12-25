<?php

declare(strict_types=1);

namespace App\State;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class InfoFieldsWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $info = Workflow::getInfo();
        yield Workflow::timer(1);

        return [
            $info->execution->getID(),
            $info->execution->getRunID(),
            $info->type->name,
            $info->taskQueue,
            $info->namespace,
            $info->attempt,
            $info->historyLength,
            $info->historySize,
            $info->shouldContinueAsNew,
            $info->cronSchedule,
            $info->continuedExecutionRunId,
            $info->firstExecutionRunId,
            $info->originalExecutionRunId,
            $info->parentNamespace,
            $info->rootExecution?->getID(),
            $info->parentExecution?->getID(),
            $info->searchAttributes,
            $info->memo,
            $info->binaryChecksum,
            $info->priority->priorityKey,
            $info->priority->fairnessKey,
            $info->retryOptions?->maximumAttempts,
            $info->executionTimeout->s,
            $info->runTimeout->s,
            $info->taskTimeout->s,
            $info->typedSearchAttributes->count(),
            Workflow::getStackTrace(),
            Workflow::getLastCompletionResult('int') ?? 0,
        ];
    }
}
