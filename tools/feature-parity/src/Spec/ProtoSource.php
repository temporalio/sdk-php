<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\FeatureParity\Spec;

final readonly class ProtoSource
{
    public function __construct(
        public string $name,
        public string $dir,
        public string $packagePrefix,
        public array $services,
        public array $workerRpcs,
    ) {}

    public static function temporalApi(string $dir): self
    {
        return new self(
            'temporalio/api',
            $dir,
            '.temporal.api.',
            [
                '.temporal.api.workflowservice.v1.WorkflowService',
                '.temporal.api.operatorservice.v1.OperatorService',
            ],
            [
                'PollWorkflowTaskQueue',
                'RespondWorkflowTaskCompleted',
                'RespondWorkflowTaskFailed',
                'PollActivityTaskQueue',
                'RespondQueryTaskCompleted',
                'ResetStickyTaskQueue',
                'ShutdownWorker',
                'PollNexusTaskQueue',
                'RespondNexusTaskCompleted',
                'RespondNexusTaskFailed',
                'RecordWorkerHeartbeat',
            ],
        );
    }
}
