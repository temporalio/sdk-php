<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ThenWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return yield Workflow::timer(1)->then(static function () {
            Workflow::executeActivity('a', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'int');

            return 'done';
        });
    }
}
