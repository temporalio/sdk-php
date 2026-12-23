<?php

declare(strict_types=1);

namespace Example\Types;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Sure
{
    public $answer;

    #[WorkflowMethod]
    public function run()
    {
        $this->answer = yield Workflow::executeActivity('confirm', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'true');

        return 1;
    }
}
