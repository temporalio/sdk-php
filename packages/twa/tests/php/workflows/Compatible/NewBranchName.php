<?php

declare(strict_types=1);

namespace App\Compatible;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NewBranchName
{
    #[WorkflowMethod('Example')]
    public function run()
    {
        $count = yield Workflow::executeActivity('New.Hello.greet', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'int');
        if ($count === 5) {
            yield Workflow::executeActivity('Mail.send', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'int');
        }
    }
}
