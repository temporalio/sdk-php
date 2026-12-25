<?php

declare(strict_types=1);

namespace App\Messages;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

final class Refund
{
    private int $total = 0;

    public function onCancel(int $amount): void
    {
        $this->total += $amount;
    }

    public function change(int $amount): int
    {
        return $this->total += $amount;
    }

    public function total(): int
    {
        return $this->total;
    }
}

#[WorkflowInterface]
final class ForeignHandlerWorkflow
{
    private Refund $refund;

    #[WorkflowMethod('ForeignHandler')]
    public function run()
    {
        $this->refund = new Refund();
        Workflow::registerSignal('cancel', [$this->refund, 'onCancel']);
        Workflow::registerUpdate('change', $this->refund->change(...));
        yield Workflow::timer(1);

        return $this->refund->total();
    }
}
