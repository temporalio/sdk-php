<?php

declare(strict_types=1);

namespace App\Compatible;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NewSuffix
{
    #[WorkflowMethod('Example')]
    public function run(bool $child)
    {
        if ($child) {
            yield Workflow::executeChildWorkflow('New.Hello.greet', [], null, 'int');
            yield Workflow::executeChildWorkflow('Mail.notify', [], null, 'int');
        } else {
            yield Workflow::executeActivity('New.Hello.greet', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'int');
            yield Workflow::executeActivity('Mail.notify', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'int');
        }
    }
}
