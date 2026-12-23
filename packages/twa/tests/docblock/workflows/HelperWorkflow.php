<?php

declare(strict_types=1);

namespace Shop;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class HelperWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $payments = Stubs::make(Payments::class);

        return yield $payments->pay(10);
    }
}
