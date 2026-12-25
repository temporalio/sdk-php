<?php

declare(strict_types=1);

namespace Shop;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ConfigWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return config('shop.limit');
    }
}
