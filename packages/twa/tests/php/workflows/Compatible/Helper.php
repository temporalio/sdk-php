<?php

declare(strict_types=1);

namespace App\Compatible;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Helper
{
    #[WorkflowMethod('Example')]
    public function run()
    {
        yield $this->first();
    }

    private function first()
    {
        return Workflow::executeActivity('alpha', [1], ActivityOptions::new()->withStartToCloseTimeout(10), 'int');
    }
}
