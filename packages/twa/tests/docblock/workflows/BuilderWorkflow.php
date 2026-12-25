<?php

declare(strict_types=1);

namespace Shop;

use Acme\Builder\Temporal;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class BuilderWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $payments = Temporal::newActivity()->withStartToCloseTimeout(5)->build(Payments::class);

        return yield $payments->pay(10);
    }
}
