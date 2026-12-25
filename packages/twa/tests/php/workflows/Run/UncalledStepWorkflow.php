<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

trait UncalledStepPart
{
    private mixed $outcome = null;

    private function answer(callable $step): void
    {
        $this->outcome = $step();
    }
}

#[WorkflowInterface]
final class UncalledStepWorkflow
{
    use UncalledStepPart;

    #[WorkflowMethod('UncalledStep')]
    public function run()
    {
        $this->outcome = 'done';

        return $this->outcome;
    }
}
