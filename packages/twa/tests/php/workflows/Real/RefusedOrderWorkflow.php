<?php

declare(strict_types=1);

namespace App\Real;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class RefusedOrderWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        try {
            throw new OrderRefused('refused');
        } catch (\Throwable $failure) {
            if ($failure instanceof OrderRefused && $failure->status() === 402) {
                yield Shop::activities()->report('refused');
            }
        }
    }
}
