<?php

declare(strict_types=1);

namespace App\Compatible;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class OldBranchName
{
    #[WorkflowMethod('Example')]
    public function run()
    {
        $count = yield Workflow::executeActivity('Old.Greeting.greet', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'int');
        if ($count === 5) {
            yield Workflow::executeActivity('Mail.send', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'int');
        }
    }
}
