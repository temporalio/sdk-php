<?php

declare(strict_types=1);

namespace Example\Absent;

use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class OpenOrder
{
    private bool $isPaid = false;
    private bool $hasCustomer = false;

    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::await(fn(): bool => $this->isPaid || $this->hasCustomer);
        yield Workflow::await(fn(): bool => $this->hasCustomer);
    }

    #[SignalMethod]
    public function pay(): void
    {
        $this->isPaid = true;
    }

    #[SignalMethod]
    public function submitCustomer(Customer $customer): void
    {
        $customer->confirm();
        $this->hasCustomer = true;
    }
}
