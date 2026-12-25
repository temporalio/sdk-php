<?php

namespace Example;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class FilteredNames
{
    #[WorkflowMethod]
    public function run()
    {
        $options = ActivityOptions::new()->withStartToCloseTimeout(5);
        $names = yield Workflow::executeActivity('names', [], $options);

        return \array_filter($names, static fn($name) => $name !== '');
    }
}
