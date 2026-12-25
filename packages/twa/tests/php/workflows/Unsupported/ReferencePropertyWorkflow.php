<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReferencePropertyWorkflow
{
    private int $total = 0;

    #[WorkflowMethod('ReferenceProperty')]
    public function run()
    {
        yield Workflow::timer(1);
        $this->change($this->total);

        return $this->total;
    }

    private function change(int &$value): void
    {
        $value++;
    }
}
