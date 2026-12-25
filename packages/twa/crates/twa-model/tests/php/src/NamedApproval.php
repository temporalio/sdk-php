<?php

namespace Example;

use Temporal\DataConverter\ValuesInterface;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NamedApproval
{
    private bool $isApproved = false;

    #[WorkflowMethod]
    public function run()
    {
        Workflow::registerDynamicSignal(function (string $name, ValuesInterface $arguments): void {
            $this->isApproved = $name === 'approve';
        });
        yield Workflow::await(fn() => $this->isApproved);

        return 'approved';
    }
}
