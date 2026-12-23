<?php

declare(strict_types=1);

namespace Shop;

use Acme\Builder\Temporal;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ChildBuilderWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shipping = Temporal::newChild()->build(Shipping::class);

        return yield $shipping->ship(10);
    }
}
