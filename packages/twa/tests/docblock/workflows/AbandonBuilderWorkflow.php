<?php

declare(strict_types=1);

namespace Shop;

use Acme\Builder\Temporal;
use Temporal\Activity\ActivityCancellationType;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class AbandonBuilderWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $payments = Temporal::newActivity()->withCancellationType(ActivityCancellationType::ABANDON)->build(Payments::class);

        return yield $payments->pay(10);
    }
}
