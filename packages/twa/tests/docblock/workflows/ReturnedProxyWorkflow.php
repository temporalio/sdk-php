<?php

declare(strict_types=1);

namespace Shop;

use Acme\Builder\Factory;
use Temporal\Internal\Workflow\ActivityProxy;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReturnedProxyWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return yield $this->payments()->pay(10);
    }

    /**
     * @return ActivityProxy<Payments>
     */
    private function payments(): ActivityProxy
    {
        return Factory::proxy(Payments::class);
    }
}
