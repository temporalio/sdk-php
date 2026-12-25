<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Activity\ActivityCancellationType;
use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ActivityCancellationWorkflow
{
    #[WorkflowMethod]
    public function run(bool $wait): \Generator
    {
        $activities = Workflow::newUntypedActivityStub(ActivityOptions::new());
        if ($wait) {
            $activities = Workflow::newUntypedActivityStub(
                ActivityOptions::new()->withCancellationType(ActivityCancellationType::WAIT_CANCELLATION_COMPLETED),
            );
        }

        return yield $activities->execute('hello', ['Ann'], 'string');
    }
}
