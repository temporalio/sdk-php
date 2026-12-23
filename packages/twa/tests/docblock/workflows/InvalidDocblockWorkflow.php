<?php

declare(strict_types=1);

namespace Shop;

use Acme\Builder\Factory;
use Temporal\Internal\Workflow\ActivityProxy;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class InvalidDocblockWorkflow
{
    /** @var Payments|ActivityProxy ÿ */
    private ActivityProxy $payments;

    public function __construct()
    {
        $this->payments = Factory::untyped(Payments::class);
    }

    #[WorkflowMethod]
    public function run()
    {
        return yield $this->payments->pay(10);
    }
}
