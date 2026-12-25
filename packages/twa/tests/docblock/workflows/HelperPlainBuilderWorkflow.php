<?php

declare(strict_types=1);

namespace Shop;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class HelperPlainBuilderWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $payments = Steps::plain()->build(Payments::class);

        return yield $payments->pay(10);
    }
}
