<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ApprovalWorkflow
{
    private bool $approved = false;

    private bool $ready = false;

    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::await(fn() => $this->ready && $this->approved);
        yield Shop::activities()->ship();
    }

    #[SignalMethod]
    public function approve(bool $approved): void
    {
        $this->approved = $approved;
    }

    #[SignalMethod]
    public function prepare(): void
    {
        $this->ready = true;
    }
}
