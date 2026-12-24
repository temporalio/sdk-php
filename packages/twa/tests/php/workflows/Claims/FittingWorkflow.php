<?php

declare(strict_types=1);

namespace App\Claims;

use App\Branches\Shop;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class FittingWorkflow
{
    private int $count = 0;

    #[WorkflowMethod]
    public function run()
    {
        $this->count = yield Shop::activities()->order();
    }
}
