<?php

declare(strict_types=1);

namespace Example\Claims;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Orders
{
    #[WorkflowMethod]
    public function run()
    {
        return config('orders');
    }
}
