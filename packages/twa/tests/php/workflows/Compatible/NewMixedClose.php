<?php

declare(strict_types=1);

namespace App\Compatible;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NewMixedClose
{
    #[WorkflowMethod('Flow')]
    public function run(bool $stop)
    {
        if ($stop) {
            yield Workflow::executeActivity('post', [7], ActivityOptions::new()->withStartToCloseTimeout(9), 'int');
            return yield Workflow::continueAsNew('Flow', [false]);
        }
        yield Workflow::executeActivity('load', [7], ActivityOptions::new()->withStartToCloseTimeout(9), 'int');
        yield Workflow::executeActivity('post', [7], ActivityOptions::new()->withStartToCloseTimeout(9), 'int');
        yield Workflow::timer(4);
    }
}
