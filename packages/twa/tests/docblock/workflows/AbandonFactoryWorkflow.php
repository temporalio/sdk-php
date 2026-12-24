<?php

declare(strict_types=1);

namespace Shop;

use Acme\Builder\Factory;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class AbandonFactoryWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return yield Factory::activity(Payments::class, cancellationType: 2)->pay(10);
    }
}
