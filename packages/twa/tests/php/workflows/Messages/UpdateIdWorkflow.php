<?php

declare(strict_types=1);

namespace App\Messages;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UpdateIdWorkflow
{
    private array $ids = [];
    private bool $isCalled = false;

    #[Workflow\SignalMethod('note')]
    public function note(): void
    {
        $this->ids[] = Workflow::getUpdateContext()?->getUpdateId() ?? 'signal';
        $this->isCalled = true;
    }

    #[Workflow\UpdateMethod('add')]
    public function add()
    {
        yield Workflow::timer(1);
        $id = Workflow::getUpdateContext()->getUpdateId();
        $this->ids[] = $id;
        $this->isCalled = true;

        return $id;
    }

    #[WorkflowMethod('UpdateId')]
    public function run()
    {
        yield Workflow::await(fn() => $this->isCalled);

        return [$this->ids, Workflow::getUpdateContext() === null];
    }
}
