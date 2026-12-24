<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReferenceGeneratorWorkflow
{
    #[WorkflowMethod('ReferenceGenerator')]
    public function run()
    {
        $total = 0;
        $change = $this->change($total);
        yield Workflow::async(static fn(): \Generator => yield from $change);

        return $total;
    }

    private function change(int &$value): \Generator
    {
        yield Workflow::timer(1);
        $value++;
    }
}
