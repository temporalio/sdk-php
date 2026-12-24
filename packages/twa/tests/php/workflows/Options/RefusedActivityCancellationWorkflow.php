<?php

declare(strict_types=1);

namespace App\Options;

use Temporal\Activity\ActivityCancellationType;
use Temporal\Activity\ActivityOptions;
use Temporal\Exception\MarshallerException;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class RefusedActivityCancellationWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $options = ActivityOptions::new()->withStartToCloseTimeout(5)->withCancellationType(ActivityCancellationType::Abandon);
        try {
            return yield Workflow::executeActivity('a', [], $options);
        } catch (MarshallerException $e) {
            return [$e->getMessage(), $e->getPrevious()?->getMessage()];
        }
    }
}
