<?php

declare(strict_types=1);

namespace Shop;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class HelperAbandonBuilderWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $payments = Steps::abandoning()->build(Payments::class);

        return yield $payments->pay(10);
    }
}
