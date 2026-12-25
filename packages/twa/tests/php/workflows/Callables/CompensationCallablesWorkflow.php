<?php

declare(strict_types=1);

namespace App\Callables;

use App\Real\Shop;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CompensationCallablesWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $saga = new Workflow\Saga();
        $saga->addCompensation([$this, 'cancel']);
        $saga->addCompensation([self::class, 'report']);
        yield $saga->compensate();
    }

    public function cancel(): \Generator
    {
        yield Shop::activities()->deploy();
    }

    public static function report(): \Generator
    {
        yield Shop::activities()->report('refund');
    }
}
