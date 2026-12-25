<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class RefundedRowsWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $rows = yield $shop->rows();
        array_walk($rows, static fn(array $row) => $shop->refund());
        yield Workflow::timer(1);
    }
}
