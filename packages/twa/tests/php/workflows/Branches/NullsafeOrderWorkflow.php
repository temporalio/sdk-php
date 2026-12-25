<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NullsafeOrderWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $order = $this->labelled(yield $shop->order());
        $label = $order?->label();
        if ($order) {
            yield $shop->refund();
        }

        return $label;
    }

    private function labelled(?Labelled $order): ?Labelled
    {
        return $order;
    }
}
