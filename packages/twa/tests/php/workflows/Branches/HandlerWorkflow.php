<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Workflow;
use Temporal\Workflow\QueryMethod;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\UpdateMethod;
use Temporal\Workflow\UpdateValidatorMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class HandlerWorkflow
{
    private bool $approved = false;

    private bool $ended = false;

    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::await(fn() => $this->ended);
    }

    #[SignalMethod]
    public function approve(bool $approved)
    {
        $this->approved = $approved;
        if ($approved) {
            yield Shop::activities()->ship();
        } else {
            yield Shop::activities()->refund();
        }
        $this->ended = true;
    }

    #[UpdateMethod]
    public function change(bool $approved): string
    {
        $this->ended = true;

        return $approved ? 'approved' : 'rejected';
    }

    #[UpdateMethod]
    public function check(bool $approved): string
    {
        $this->ended = true;

        return 'checked';
    }

    #[UpdateValidatorMethod(forUpdate: 'check')]
    public function validateCheck(bool $approved): void
    {
        if (!$approved) {
            throw new \InvalidArgumentException('rejected');
        }
    }

    #[QueryMethod]
    public function state(): string
    {
        return $this->approved ? 'approved' : 'rejected';
    }

    #[QueryMethod]
    public function kind(): string
    {
        return $this->approved ? 'order' : 'order';
    }
}
