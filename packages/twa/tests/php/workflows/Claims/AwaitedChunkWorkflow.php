<?php

declare(strict_types=1);

namespace App\Claims;

use App\Branches\Shop;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class AwaitedChunkWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $order = yield Shop::activities()->order();
        yield Workflow::await(fn() => \array_chunk($order, 2) !== null);
    }
}
