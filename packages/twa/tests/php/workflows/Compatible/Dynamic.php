<?php

declare(strict_types=1);

namespace App\Compatible;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Dynamic
{
    #[WorkflowMethod('Example')]
    public function run(string $id)
    {
        yield Workflow::executeActivity('alpha', [1], ActivityOptions::new()->withStartToCloseTimeout(10)->withActivityId($id), 'int');
    }
}
