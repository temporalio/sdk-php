<?php

declare(strict_types=1);

namespace App\Claims;

use App\Branches\Shop;
use Temporal\Workflow\QueryMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class QueriedChunkWorkflow
{
    private $order = [];

    #[WorkflowMethod]
    public function run()
    {
        $this->order = yield Shop::activities()->order();
    }

    #[QueryMethod]
    public function chunks()
    {
        return \array_chunk($this->order, 2);
    }
}
