<?php

declare(strict_types=1);

namespace App\Lines;

use Temporal\Activity\ActivityOptions;
use Temporal\Internal\Workflow\ActivityProxy;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ArrayLinesWorkflow
{
    private ActivityProxy|Ledger $ledger;

    public function __construct()
    {
        $this->ledger = Workflow::newActivityStub(Ledger::class, ActivityOptions::new()->withStartToCloseTimeout(5));
    }

    #[WorkflowMethod('ArrayLines')]
    public function run()
    {
        $total = 0;
        $receipt = ['amount' => yield $this->ledger->cost(), 'lines' => []];
        foreach ($receipt['lines'] as $line) {
            $total += $line['amount'];
        }
        $receipt = ['amount' => yield $this->ledger->cost(), 'lines' => [['amount' => 2]]];
        foreach ($receipt['lines'] as $line) {
            $total += $line['amount'];
        }

        return $total + $receipt['amount'];
    }
}
