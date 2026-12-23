<?php

declare(strict_types=1);

namespace App\Unsupported;

use App\Activities;
use Temporal\Activity\ActivityCancellationType;
use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class HelperAbandonWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $activities = Workflow::newActivityStub(Activities::class, $this->options(5));

        return yield $activities->withdraw('A', 'ref', 1);
    }

    private function options(int $seconds): ActivityOptions
    {
        return ActivityOptions::new()->withStartToCloseTimeout($seconds)->withCancellationType(ActivityCancellationType::ABANDON);
    }
}
