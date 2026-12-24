<?php

declare(strict_types=1);

namespace Shop;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ChildHelperWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shipping = Children::awaited(Shipping::class);

        return yield $shipping->ship(10);
    }
}
