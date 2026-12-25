<?php

declare(strict_types=1);

namespace App\Claims;

use App\Branches\Shop;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class AwaitedTotalWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $order = yield Shop::activities()->order();
        yield Workflow::await(fn() => $order + 1 !== null);
    }
}
