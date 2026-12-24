<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ClearedOrderWorkflow
{
    private $order;

    #[WorkflowMethod]
    public function run($order)
    {
        $this->order = $order;
        $shop = Shop::activities();
        if ($this->order) {
            yield $shop->refund();
        }
        $this->order = null;
        if ($this->order) {
            yield $shop->refund();
        }
        $this->order = $order;
        if ($this->order) {
            yield $shop->ship();
        }
    }
}
