<?php

declare(strict_types=1);

namespace App\Lines;

use Temporal\Activity\ActivityOptions;
use Temporal\Internal\Workflow\ActivityProxy;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReusedReceiptWorkflow
{
    private ActivityProxy|Ledger $ledger;

    public function __construct()
    {
        $this->ledger = Workflow::newActivityStub(Ledger::class, ActivityOptions::new()->withStartToCloseTimeout(5));
    }

    #[WorkflowMethod('ReusedReceipt')]
    public function run()
    {
        $receipt = yield $this->ledger->load();
        $total = $receipt->amount;
        $receipt = yield $this->ledger->refund();

        return $total - $receipt->amount;
    }
}
