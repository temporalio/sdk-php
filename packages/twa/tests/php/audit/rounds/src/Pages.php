<?php

declare(strict_types=1);

namespace Example\Rounds;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Pages
{
    #[WorkflowMethod]
    public function run(): \Generator
    {
        $page = 1;
        while (yield Workflow::executeActivity('import', [$page], ActivityOptions::new()->withStartToCloseTimeout(5), 'bool')) {
            $page++;
        }
    }
}
