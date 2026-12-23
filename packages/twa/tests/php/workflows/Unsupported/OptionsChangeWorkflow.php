<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class OptionsChangeWorkflow
{
    private int $count = 0;

    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::executeActivity(
            'job',
            [],
            ActivityOptions::new()->withActivityId($this->nextId())->withStartToCloseTimeout(10),
            'int',
        );

        return $this->count;
    }

    private function nextId(): string
    {
        return 'job-' . (++$this->count);
    }
}
