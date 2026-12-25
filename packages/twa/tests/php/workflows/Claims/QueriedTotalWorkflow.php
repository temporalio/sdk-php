<?php

declare(strict_types=1);

namespace App\Claims;

use App\Branches\Shop;
use Temporal\Workflow\QueryMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class QueriedTotalWorkflow
{
    private $order = 0;

    #[WorkflowMethod]
    public function run()
    {
        $this->order = yield Shop::activities()->order();
    }

    #[QueryMethod]
    public function total()
    {
        return $this->order + 1;
    }
}
