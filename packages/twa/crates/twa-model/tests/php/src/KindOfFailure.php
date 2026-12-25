<?php

namespace Example;

use Temporal\Exception\Failure\ApplicationFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class KindOfFailure
{
    #[WorkflowMethod]
    public function run()
    {
        try {
            throw new ApplicationFailure('no', 'Refused', true);
        } catch (ApplicationFailure $failure) {
            yield Workflow::await(static fn() => $failure->getType() === 'Refused');
        }

        return 'refused';
    }
}
