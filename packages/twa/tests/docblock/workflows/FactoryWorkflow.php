<?php

declare(strict_types=1);

namespace Shop;

use Acme\Builder\Factory;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class FactoryWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return yield Factory::activity(Payments::class, timeout: 9)->pay(10);
    }
}
