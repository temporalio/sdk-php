<?php

declare(strict_types=1);

namespace App\Compatible;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class OriginalNames
{
    #[WorkflowMethod('Example')]
    public function run(bool $child)
    {
        if ($child) {
            yield Workflow::executeChildWorkflow('Old.Greeting.greet', [], null, 'int');
            yield Workflow::executeChildWorkflow('Mail.send', [], null, 'int');
        } else {
            yield Workflow::executeActivity('Old.Greeting.greet', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'int');
            yield Workflow::executeActivity('Mail.send', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'int');
        }
    }
}
