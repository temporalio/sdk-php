<?php

declare(strict_types=1);

namespace App\Real;

use Temporal\Exception\Failure\ApplicationFailure;
use Temporal\Workflow;
use Temporal\Workflow\Mutex;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInit;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class RefusedStartWorkflow
{
    private Mutex $lock;

    private bool $isOpen = false;

    #[WorkflowInit]
    public function __construct(bool $isValid)
    {
        $isValid or throw new ApplicationFailure('refused', 'Refused', true);
        $this->lock = new Mutex();
    }

    #[WorkflowMethod]
    public function run(bool $isValid)
    {
        yield Workflow::await(fn(): bool => $this->isOpen);
    }

    #[SignalMethod]
    public function open()
    {
        yield $this->lock;
        $this->isOpen = true;
    }
}
