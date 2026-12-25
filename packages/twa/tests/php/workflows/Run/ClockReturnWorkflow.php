<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ClockReturnWorkflow
{
    private int $stamp = 0;

    #[WorkflowMethod('ClockReturn')]
    public function run()
    {
        $this->stamp = $this->stamp();

        return 'done';
    }

    private function stamp(): int
    {
        return \time();
    }
}
