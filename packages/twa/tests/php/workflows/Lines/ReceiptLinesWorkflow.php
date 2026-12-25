<?php

declare(strict_types=1);

namespace App\Lines;

use Temporal\Activity\ActivityOptions;
use Temporal\Internal\Workflow\ActivityProxy;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReceiptLinesWorkflow
{
    private ActivityProxy|Ledger $ledger;

    public function __construct()
    {
        $this->ledger = Workflow::newActivityStub(Ledger::class, ActivityOptions::new()->withStartToCloseTimeout(5));
    }

    #[WorkflowMethod('ReceiptLines')]
    public function run()
    {
        $receipt = yield $this->ledger->load();
        $total = 0;
        foreach ($receipt->lines as $line) {
            $total += $line->amount;
        }

        return $total;
    }
}
