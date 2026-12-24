<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class TimedApprovalWorkflow
{
    private bool $approved = false;

    private bool $ready = false;

    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        if (yield Workflow::awaitWithTimeout(5, fn() => $this->approved)) {
            yield $shop->ship();
        } else {
            yield $shop->refund();
        }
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
